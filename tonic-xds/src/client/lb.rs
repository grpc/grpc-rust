/*
 *
 * Copyright 2025 gRPC authors.
 *
 * Permission is hereby granted, free of charge, to any person obtaining a copy
 * of this software and associated documentation files (the "Software"), to
 * deal in the Software without restriction, including without limitation the
 * rights to use, copy, modify, merge, publish, distribute, sublicense, and/or
 * sell copies of the Software, and to permit persons to whom the Software is
 * furnished to do so, subject to the following conditions:
 *
 * The above copyright notice and this permission notice shall be included in
 * all copies or substantial portions of the Software.
 *
 * THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
 * IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
 * FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
 * AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
 * LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING
 * FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS
 * IN THE SOFTWARE.
 *
 */

use crate::client::cluster::{
    ClusterChannel, ClusterChannelFactory, ClusterClient, ClusterRef, ConnectSignal,
};
use crate::client::pre_lb::{PreLbAction, PreLbHook};
use crate::client::route::RouteDecision;
use crate::common::async_util::BoxFuture;
use crate::xds::cache::{ClusterError, ClusterWatches};
use http::{Request, Response};
use std::hash::Hash;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};
use tower::ServiceExt;
use tower::{BoxError, Service, discover::Change, load::Load};

/// A pinned, boxed stream of endpoint changes for Tower's `Discover`-based
/// load balancers.
pub(crate) type BoxDiscover<Endpoint, S> =
    Pin<Box<dyn futures_core::Stream<Item = Result<Change<Endpoint, S>, BoxError>> + Send>>;

/// Trait for discovering cluster endpoints.
///
/// Implementations resolve a cluster and its router-supplied [`ClusterWatches`]
/// into a stream of endpoint changes (`Change::Insert` / `Change::Remove`). The
/// xDS-backed implementation is
/// [`XdsClusterDiscovery`](crate::xds::cluster_discovery::XdsClusterDiscovery).
pub(crate) trait ClusterDiscovery<Endpoint, S>: Send + Sync + 'static {
    fn discover_cluster(
        &self,
        cluster_name: &str,
        watches: ClusterWatches,
    ) -> BoxDiscover<Endpoint, S>;
}

/// Errors that can occur during load balancing.
#[derive(Debug, Clone, thiserror::Error)]
pub(crate) enum LoadBalancingError {
    #[error("No routing decision extension from the routing layer available")]
    NoRoutingDecision,
    /// The routing decision carries no client for its cluster. The xDS router
    /// attaches one for every cluster in the route config, so this indicates a
    /// router that provisions no clients.
    #[error("routing decision carries no client for cluster '{0}'")]
    NoClusterClient(String),
    /// The routed cluster's CDS or EDS resource failed (gRFC A74), surfaced as
    /// `UNAVAILABLE`.
    #[error("{}", .0.message())]
    ClusterUnavailable(#[source] tonic::Status),
}

impl LoadBalancingError {
    fn cluster_unavailable(cluster: &str, err: &ClusterError) -> Self {
        Self::ClusterUnavailable(tonic::Status::unavailable(format!(
            "cluster '{cluster}' unavailable: {err}"
        )))
    }
}

/// A Tower Service that sends each request to the cluster client carried by its
/// [`RouteDecision`], or fails it with the error carried instead. A pre-LB
/// interceptor, if installed, runs first and may complete the attempt instead.
pub(crate) struct XdsLbService<ReqBody, ResBody> {
    pre_lb: Option<Arc<PreLbHook<ReqBody, ResBody>>>,
}

impl<ReqBody, ResBody> XdsLbService<ReqBody, ResBody> {
    pub(crate) fn new(pre_lb: Option<Arc<PreLbHook<ReqBody, ResBody>>>) -> Self {
        Self { pre_lb }
    }
}

impl<ReqBody, ResBody> Clone for XdsLbService<ReqBody, ResBody> {
    fn clone(&self) -> Self {
        Self::new(self.pre_lb.clone())
    }
}

impl<ReqBody, ResBody> Service<Request<ReqBody>> for XdsLbService<ReqBody, ResBody>
where
    ReqBody: Send + 'static,
    ResBody: Send + 'static,
{
    type Response = Response<ResBody>;
    type Error = BoxError;
    type Future = BoxFuture<Result<Self::Response, Self::Error>>;

    fn poll_ready(&mut self, _cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        // Under xDS, the destination cluster is decided by the routing layer, which takes
        // the request as an input. Therefore, we cannot determine readiness without
        // knowing the target cluster, which is tied to the request.
        Poll::Ready(Ok(()))
    }

    fn call(&mut self, mut request: Request<ReqBody>) -> Self::Future {
        let Some(decision) = request.extensions_mut().get_mut::<RouteDecision>() else {
            return Box::pin(async move { Err(LoadBalancingError::NoRoutingDecision.into()) });
        };
        // Taken rather than cloned so the request, once queued in the cluster's
        // channel, does not keep that channel's client alive. Each retry attempt
        // starts from the retry layer's copy of the request, which still has it.
        let cluster_ref = decision.cluster_ref.take();
        // The interceptor runs only for a cluster whose CDS resource resolved.
        let channel = match (&self.pre_lb, decision.cluster_cds.take()) {
            (Some(pre_lb), Some(cds)) => {
                let cluster = pre_lb.routed_cluster(cds);
                match pre_lb.on_attempt(request, &cluster) {
                    PreLbAction::Continue(continued) => {
                        request = continued;
                        cluster_channel(cluster_ref, cluster.name())
                    }
                    PreLbAction::Override(response) => return response,
                }
            }
            _ => cluster_channel(cluster_ref, &decision.cluster),
        };
        let mut channel = match channel {
            Ok(channel) => channel,
            Err(err) => return Box::pin(async move { Err(err.into()) }),
        };

        // The actual load-balancing will be performed by the cluster's balancer.
        Box::pin(async move {
            // This will block until the first endpoint is available.
            channel.ready().await?;
            channel.call(request).await
        })
    }
}

/// The channel of `cluster`'s client in `cluster_ref`, or the error to fail the
/// attempt with.
fn cluster_channel<ReqBody, ResBody>(
    cluster_ref: Option<Result<ClusterRef, ClusterError>>,
    cluster: &str,
) -> Result<ClusterChannel<Request<ReqBody>, Response<ResBody>>, LoadBalancingError>
where
    ReqBody: Send + 'static,
    ResBody: 'static,
{
    match cluster_ref {
        Some(Ok(cluster_ref)) => cluster_ref
            .client::<Request<ReqBody>, Response<ResBody>>()
            .map(ClusterClient::channel)
            .ok_or_else(|| LoadBalancingError::NoClusterClient(cluster.to_owned())),
        Some(Err(err)) => Err(LoadBalancingError::cluster_unavailable(cluster, &err)),
        None => Err(LoadBalancingError::NoClusterClient(cluster.to_owned())),
    }
}

/// [`ClusterChannelFactory`] backed by a [`ClusterDiscovery`], balancing each
/// cluster's endpoints with Tower's P2C balancer.
pub(crate) struct TowerP2cClusterChannelFactory<Endpoint, S> {
    discovery: Arc<dyn ClusterDiscovery<Endpoint, S>>,
}

impl<Endpoint, S> TowerP2cClusterChannelFactory<Endpoint, S> {
    pub(crate) fn new(discovery: Arc<dyn ClusterDiscovery<Endpoint, S>>) -> Self {
        Self { discovery }
    }
}

impl<Req, Endpoint, S> ClusterChannelFactory<Req, S::Response>
    for TowerP2cClusterChannelFactory<Endpoint, S>
where
    Req: Send + 'static,
    Endpoint: Hash + Eq + Clone + Send + 'static,
    S: Service<Req> + Load + Send + 'static,
    S::Response: Send + 'static,
    S::Error: Into<BoxError>,
    S::Future: Send + 'static,
    <S as Load>::Metric: std::fmt::Debug,
{
    fn make(
        &self,
        cluster_name: &str,
        watches: ClusterWatches,
        connect: ConnectSignal,
    ) -> ClusterChannel<Req, S::Response> {
        ClusterChannel::from_discover(
            self.discovery.discover_cluster(cluster_name, watches),
            connect,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::client::pre_lb::RoutedCluster;
    use crate::client::retry::{GrpcRetryClassifier, RetryConfig, RetryLayer, RetrySharedConfig};
    use crate::xds::resource::ClusterResource;
    use crate::xds::resource::cluster::LbPolicy;
    use shared_http_body::SharedBody;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tonic::body::Body as TonicBody;

    type Lb = XdsLbService<(), &'static str>;
    type Seen = Arc<Mutex<Vec<String>>>;

    const EDS_ERROR: &str = "EDS resource 'c': does not exist";

    fn cds() -> Arc<ClusterResource> {
        Arc::new(ClusterResource {
            name: "c".into(),
            eds_service_name: None,
            lb_policy: LbPolicy::RoundRobin,
            security: None,
            circuit_breaking: Default::default(),
            outlier_detection: Default::default(),
        })
    }

    /// A client for cluster `c` that answers "lb" and counts its calls.
    fn counting_client(calls: &Arc<AtomicUsize>) -> ClusterRef {
        let calls = Arc::clone(calls);
        let svc = tower::service_fn(
            move |_: Request<()>| -> BoxFuture<Result<Response<&'static str>, BoxError>> {
                calls.fetch_add(1, Ordering::SeqCst);
                Box::pin(async { Ok(Response::new("lb")) })
            },
        );
        ClusterRef::from_channel(
            "c",
            ClusterChannel::from_service(svc, ConnectSignal::default()),
        )
    }

    fn request(
        cluster_ref: Option<Result<ClusterRef, ClusterError>>,
        cluster_cds: Option<Arc<ClusterResource>>,
    ) -> Request<()> {
        let mut request = Request::new(());
        request.extensions_mut().insert(RouteDecision {
            cluster: "c".into(),
            request_hash: None,
            retry_config: None,
            max_stream_duration: None,
            cluster_ref,
            cluster_cds,
        });
        request
    }

    /// An interceptor that records each attempt's cluster, then overrides the
    /// attempt with "override" or continues it.
    fn interceptor(seen: &Seen, overrides: bool) -> Option<Arc<PreLbHook<(), &'static str>>> {
        let seen = Arc::clone(seen);
        let hook = PreLbHook::for_test(move |request: Request<()>, cluster: &RoutedCluster| {
            seen.lock().unwrap().push(cluster.name().to_owned());
            if overrides {
                PreLbAction::Override(Box::pin(async { Ok(Response::new("override")) }))
            } else {
                PreLbAction::Continue(request)
            }
        });
        Some(Arc::new(hook))
    }

    fn assert_unavailable(err: BoxError, cluster_error: &str) {
        let status = tonic::Status::from_error(err);
        assert_eq!(status.code(), tonic::Code::Unavailable);
        assert_eq!(
            status.message(),
            format!("cluster 'c' unavailable: {cluster_error}")
        );
    }

    #[tokio::test]
    async fn failed_cluster_fails_the_attempt_with_its_error() {
        let err = Lb::new(None)
            .oneshot(request(
                Some(Err(ClusterError(EDS_ERROR.into()))),
                Some(cds()),
            ))
            .await
            .unwrap_err();
        assert_unavailable(err, EDS_ERROR);
    }

    /// Routing runs once per call, so every retry attempt would carry the same
    /// failed cluster. The error must not be retried, even when the route's
    /// policy retries `UNAVAILABLE`.
    #[tokio::test]
    async fn failed_cluster_error_is_not_retried() {
        let retry_unavailable = RetrySharedConfig::new(
            RetryConfig::new().num_retries(3),
            Arc::new(GrpcRetryClassifier::new(vec![tonic::Code::Unavailable])),
        );
        let mut request = Request::new(TonicBody::empty());
        request.extensions_mut().insert(RouteDecision {
            cluster: "c".into(),
            request_hash: None,
            retry_config: Some(Arc::new(retry_unavailable)),
            max_stream_duration: None,
            cluster_ref: Some(Err(ClusterError(EDS_ERROR.into()))),
            cluster_cds: Some(cds()),
        });
        let attempts = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&attempts);
        let service = tower::ServiceBuilder::new()
            .layer(RetryLayer::new(Arc::new(RetrySharedConfig::grpc_default())))
            .map_request(move |request: Request<SharedBody<TonicBody>>| {
                counter.fetch_add(1, Ordering::SeqCst);
                request
            })
            .service(XdsLbService::<_, TonicBody>::new(None));

        let err = service.oneshot(request).await.unwrap_err();
        assert_unavailable(err, EDS_ERROR);
        assert_eq!(attempts.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn interceptor_continue_reaches_the_cluster_client() {
        let (seen, calls) = (Seen::default(), Arc::default());

        let response = Lb::new(interceptor(&seen, false))
            .oneshot(request(Some(Ok(counting_client(&calls))), Some(cds())))
            .await
            .unwrap();
        assert_eq!(*response.body(), "lb");
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        assert_eq!(*seen.lock().unwrap(), ["c"]);
    }

    #[tokio::test]
    async fn interceptor_override_bypasses_the_cluster_client() {
        let (seen, calls) = (Seen::default(), Arc::default());

        let response = Lb::new(interceptor(&seen, true))
            .oneshot(request(Some(Ok(counting_client(&calls))), Some(cds())))
            .await
            .unwrap();
        assert_eq!(*response.body(), "override");
        assert_eq!(calls.load(Ordering::SeqCst), 0);
        assert_eq!(seen.lock().unwrap().len(), 1);
    }

    /// The interceptor runs for a cluster whose CDS resource resolved but whose
    /// endpoints failed: continuing fails with the cluster's error, while
    /// overriding still completes the attempt.
    #[tokio::test]
    async fn interceptor_runs_for_a_cluster_whose_eds_failed() {
        let seen = Seen::default();
        let eds_failed = || request(Some(Err(ClusterError(EDS_ERROR.into()))), Some(cds()));

        let err = Lb::new(interceptor(&seen, false))
            .oneshot(eds_failed())
            .await
            .unwrap_err();
        assert_unavailable(err, EDS_ERROR);

        let response = Lb::new(interceptor(&seen, true))
            .oneshot(eds_failed())
            .await
            .unwrap();
        assert_eq!(*response.body(), "override");
        assert_eq!(seen.lock().unwrap().len(), 2);
    }

    #[tokio::test]
    async fn interceptor_skips_a_cluster_whose_cds_failed() {
        const CDS_ERROR: &str = "CDS resource 'c': does not exist";
        let seen = Seen::default();

        let err = Lb::new(interceptor(&seen, true))
            .oneshot(request(Some(Err(ClusterError(CDS_ERROR.into()))), None))
            .await
            .unwrap_err();
        assert_unavailable(err, CDS_ERROR);
        assert!(seen.lock().unwrap().is_empty());
    }
}
