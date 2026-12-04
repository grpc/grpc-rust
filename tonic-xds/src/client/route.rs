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

use crate::client::cluster::ClusterRef;
use crate::client::deadline::DeadlinePolicy;
use crate::client::retry::{RetryClassifierFactory, RetrySharedConfig};
use crate::common::async_util::BoxFuture;
use crate::xds::cache::{ClusterError, ClusterSnapshot, XdsConfig};
use crate::xds::resource::ClusterResource;
use crate::xds::resource::route_config::{
    ListenerMetadata, RouteConfigMetadata, RouteConfigResource, VirtualHostConfig,
};
use crate::xds::routing::RoutingError;
use http::{Request, Response};
use std::collections::HashMap;
use std::ops::Deref;
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::Duration;
use tower::{BoxError, Layer, Service};

/// Represents the input for routing decisions.
#[allow(dead_code)]
pub(crate) struct RouteInput<'a> {
    /// The authority (host) of the request URI.
    pub authority: &'a str,
    /// The request path (e.g. `/pkg.Service/Method`), used for path matching.
    pub path: &'a str,
    /// The HTTP headers of the request. These can be used for header-based routing decisions.
    pub headers: &'a http::HeaderMap,
}

/// Represents the routing decision made by the routing layer.
#[derive(Clone, Debug)]
pub(crate) struct RouteDecision {
    /// The name of the cluster to which the request should be routed.
    pub cluster: String,
    /// The request hash computed from the route's hash policies (gRFC A42),
    /// consumed by the ring-hash LB picker. `None` when no hash policy produced
    /// a hash, in which case the picker falls back to a random hash.
    pub request_hash: Option<u64>,
    /// The matched route's compiled retry config (RDS `RouteAction.retry_policy`),
    /// or `None` when the route sets no retry. Resolved from the [`RoutingSnapshot`]
    /// this decision was made on, so the retry layer applies the config for exactly
    /// the route the request took.
    pub retry_config: Option<Arc<RetrySharedConfig>>,
    /// The matched route's xDS max stream duration (gRFC A31), with the
    /// listener's default already applied. `None` when there is no limit.
    pub max_stream_duration: Option<Duration>,
    /// The client for `cluster`, shared with the [`RoutingSnapshot`] this
    /// decision was made on, or why it has none: its CDS or EDS resource failed.
    /// The request and its retries use this client even if the cluster leaves
    /// the route config while they are in flight. `XdsLbService` fails each
    /// attempt with the error, as gRPC's cds LB policy fails picks for a failed
    /// cluster (gRFC A74). `None` when the router provisions no cluster clients.
    pub cluster_ref: Option<Result<ClusterRef, ClusterError>>,
    /// The accepted CDS resource of `cluster`, from the same [`RoutingSnapshot`]
    /// as `cluster_ref`, for the pre-LB interceptor. `None` when the cluster's
    /// CDS resource failed or the router tracks no clusters.
    pub cluster_cds: Option<Arc<ClusterResource>>,
}

/// Request and snapshot context passed to [`PreRouteInterceptor::on_request`].
#[derive(Debug)]
pub struct PreRouteContext<'a> {
    route_metadata: &'a RouteConfigMetadata,
    listener_metadata: &'a ListenerMetadata,
    extensions: &'a http::Extensions,
}

impl<'a> PreRouteContext<'a> {
    /// Constructs a `PreRouteContext` for testing a [`PreRouteInterceptor`].
    #[cfg(any(test, feature = "testutil"))]
    #[must_use]
    pub fn new(
        route_metadata: &'a RouteConfigMetadata,
        listener_metadata: &'a ListenerMetadata,
        extensions: &'a http::Extensions,
    ) -> Self {
        Self {
            route_metadata,
            listener_metadata,
            extensions,
        }
    }

    /// Resource-level `metadata` from the active `RouteConfiguration`.
    #[must_use]
    pub fn route_metadata(&self) -> &'a RouteConfigMetadata {
        self.route_metadata
    }

    /// Resource-level `metadata` from the active LDS `Listener`.
    #[must_use]
    pub fn listener_metadata(&self) -> &'a ListenerMetadata {
        self.listener_metadata
    }

    /// Read-only view of the incoming request's [`http::Extensions`].
    #[must_use]
    pub fn extensions(&self) -> &'a http::Extensions {
        self.extensions
    }
}

/// Hook that runs before xDS route selection.
///
/// May mutate request headers using [`PreRouteContext`] (route/listener metadata
/// and request extensions) so route matching sees the result.
pub trait PreRouteInterceptor: Send + Sync + 'static {
    /// Inspects and optionally mutates `headers` using `ctx`.
    fn on_request(&self, headers: &mut http::HeaderMap, ctx: &PreRouteContext<'_>);
}

/// Validated [`RouteConfigResource`] bundled with [`ListenerMetadata`],
/// pre-compiled retry configs, and cluster clients for one consistent snapshot.
#[derive(Debug, Default)]
pub(crate) struct RoutingSnapshot {
    resource: Arc<RouteConfigResource>,
    listener_metadata: Arc<ListenerMetadata>,
    /// Index of the matched [`VirtualHostConfig`] for this channel's authority,
    /// pre-selected when [`XdsConfig`] was assembled.
    virtual_host_index: usize,
    /// Pre-compiled retry policy for each route in the matched virtual host,
    /// indexed by route position (`O(1)` lookup on the hot path). Routes that
    /// inherit a virtual-host policy share one `Arc<RetrySharedConfig>`.
    retry_policies: Vec<Option<Arc<RetrySharedConfig>>>,
    /// Each cluster the matched virtual host references, keyed by cluster name.
    /// Empty when the router provisions no cluster clients.
    clusters: HashMap<String, ClusterEntry>,
}

/// A cluster in a [`RoutingSnapshot`].
#[derive(Debug)]
pub(crate) struct ClusterEntry {
    /// A provisioned [`ClusterRef`] when CDS + EDS resolved, or else the
    /// [`ClusterError`] that requests routed to the cluster fail with.
    pub(crate) outcome: Result<ClusterRef, ClusterError>,
    /// The cluster's accepted CDS resource, or `None` when its CDS failed.
    pub(crate) cds: Option<Arc<ClusterResource>>,
}

impl RoutingSnapshot {
    /// Compiles each distinct route retry config in the matched virtual host
    /// once, using `factory` to build the transport classifier for `retry_on`.
    pub(crate) fn new(
        resource: Arc<RouteConfigResource>,
        listener_metadata: Arc<ListenerMetadata>,
        virtual_host_index: usize,
        factory: &dyn RetryClassifierFactory,
        clusters: HashMap<String, ClusterEntry>,
    ) -> Self {
        let mut compiled: HashMap<usize, Option<Arc<RetrySharedConfig>>> = HashMap::new();
        let retry_policies = resource
            .virtual_hosts
            .get(virtual_host_index)
            .map(|vhost| {
                vhost
                    .routes
                    .iter()
                    .map(|route| {
                        let config = route.retry_config.as_ref()?;
                        let key = Arc::as_ptr(config) as usize;
                        compiled
                            .entry(key)
                            .or_insert_with(|| {
                                RetrySharedConfig::from_route_retry(config, factory).map(Arc::new)
                            })
                            .clone()
                    })
                    .collect()
            })
            .unwrap_or_default();
        Self {
            resource,
            listener_metadata,
            virtual_host_index,
            retry_policies,
            clusters,
        }
    }

    /// Resource-level `metadata` from the active LDS `Listener`.
    pub(crate) fn listener_metadata(&self) -> &ListenerMetadata {
        &self.listener_metadata
    }

    /// The pre-selected [`VirtualHostConfig`] for this channel's authority.
    pub(crate) fn virtual_host(&self) -> Option<&VirtualHostConfig> {
        self.resource.virtual_hosts.get(self.virtual_host_index)
    }

    /// The compiled retry config for `route_idx` within [`Self::virtual_host`].
    pub(crate) fn retry_policy(&self, route_idx: usize) -> Option<Arc<RetrySharedConfig>> {
        self.retry_policies.get(route_idx).and_then(Clone::clone)
    }

    /// The entry for `cluster_name`, if the snapshot tracks clusters.
    pub(crate) fn cluster_entry(&self, cluster_name: &str) -> Option<&ClusterEntry> {
        self.clusters.get(cluster_name)
    }

    /// The healthy client of `cluster_name`, if one is attached.
    #[cfg(test)]
    pub(crate) fn cluster(&self, cluster_name: &str) -> Option<&ClusterRef> {
        self.clusters.get(cluster_name)?.outcome.as_ref().ok()
    }

    /// Returns `true` when `self` already reflects `config`'s route resource,
    /// listener metadata, matched virtual host, per-cluster CDS resources, and
    /// per-cluster errors (including those of clusters without endpoints,
    /// assuming healthy `ClusterRef` handles did not change).
    pub(crate) fn matches_config(&self, config: &XdsConfig) -> bool {
        Arc::ptr_eq(&self.resource, &config.route_config)
            && ListenerMetadata::arc_eq(&self.listener_metadata, &config.listener_metadata)
            && self.virtual_host_index == config.virtual_host_index
            && self.clusters.len() == config.clusters.len()
            && config.clusters.iter().all(|(name, res)| {
                let Some(entry) = self.clusters.get(name) else {
                    return false;
                };
                let same_cds = |snap: &ClusterSnapshot| {
                    entry
                        .cds
                        .as_ref()
                        .is_some_and(|cds| Arc::ptr_eq(cds, &snap.cluster))
                };
                match (&entry.outcome, res) {
                    (Ok(_), Ok(snap)) => same_cds(snap),
                    (Err(a), Err(b)) => a == b,
                    (Err(a), Ok(snap)) => {
                        same_cds(snap)
                            && snap.endpoints.is_none()
                            && *a == snap.no_endpoints_error(name)
                    }
                    _ => false,
                }
            })
    }
}

impl Deref for RoutingSnapshot {
    type Target = RouteConfigResource;
    fn deref(&self) -> &Self::Target {
        &self.resource
    }
}

/// A route config obtained in one step, to serve a single request with.
///
/// Steady-state resolutions ([`Self::Ready`] and [`Self::Failed`]) cost neither
/// an allocation nor an await, while a request racing startup can still wait
/// for the first resolution.
pub(crate) enum AcquiredConfig {
    /// A config is already in effect.
    Ready(Arc<RoutingSnapshot>),
    /// Top-level xDS configuration failed (LDS or RDS resource error).
    Failed(RoutingError),
    /// None has arrived yet; await this for the first one, bounded by an
    /// implementation-defined timeout.
    Pending(BoxFuture<Result<Arc<RoutingSnapshot>, RoutingError>>),
}

impl AcquiredConfig {
    /// Resolves to the config, awaiting only when one is not already available.
    pub(crate) async fn get(self) -> Result<Arc<RoutingSnapshot>, RoutingError> {
        match self {
            Self::Ready(config) => Ok(config),
            Self::Failed(err) => Err(err),
            Self::Pending(wait) => wait.await,
        }
    }
}

/// Trait for routing requests to clusters.
///
/// Implementations resolve a request's authority and headers into a target
/// cluster name. The xDS-backed implementation is
/// [`XdsRouter`](crate::xds::routing::XdsRouter).
pub(crate) trait Router: Send + Sync + 'static {
    /// Obtains the route config to serve one request with.
    fn acquire(&self) -> AcquiredConfig;

    /// Resolves `input` against `config`.
    fn route(
        &self,
        input: &RouteInput<'_>,
        config: &RoutingSnapshot,
    ) -> Result<RouteDecision, RoutingError>;
}

/// Tower service for routing requests to the appropriate cluster.
/// Attaches routing decision as [`RouteDecision`] to the request extensions.
/// The [`RouteDecision`] will be used by the `XdsLbService` to identify the
/// cluster to which the request should be routed.
///
/// It also enforces the call deadline (gRFC A31) from the moment the call
/// enters, through the wait for a route config and everything below it; see
/// [`crate::client::deadline`].
pub(crate) struct XdsRoutingService<S, ResBody> {
    /// The inner Tower service to which the request will be forwarded after routing decision is made.
    inner: S,
    /// The router used to make routing decisions based on the request.
    router: Arc<dyn Router>,
    /// Optional hook run before routing; may mutate request headers.
    interceptor: Option<Arc<dyn PreRouteInterceptor>>,
    /// Channel-level authority used as the routing key.
    authority: Arc<str>,
    /// How the call deadline is enforced.
    deadline: DeadlinePolicy<ResBody>,
}

// Not derived: that would needlessly require `ResBody: Clone`.
impl<S: Clone, ResBody> Clone for XdsRoutingService<S, ResBody> {
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
            router: self.router.clone(),
            interceptor: self.interceptor.clone(),
            authority: self.authority.clone(),
            deadline: self.deadline,
        }
    }
}

impl<S, B, ResBody> Service<Request<B>> for XdsRoutingService<S, ResBody>
where
    S: Service<Request<B>, Response = Response<ResBody>, Error: Into<BoxError>>
        + Clone
        + Send
        + 'static,
    S::Future: Send + 'static,
    B: Send + 'static,
    ResBody: Send + 'static,
{
    type Response = Response<ResBody>;
    type Error = BoxError;
    type Future = BoxFuture<Result<Self::Response, Self::Error>>;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        self.inner.poll_ready(cx).map_err(Into::into)
    }

    fn call(&mut self, mut request: Request<B>) -> Self::Future {
        let router = self.router.clone();
        let interceptor = self.interceptor.clone();
        let authority = self.authority.clone();
        let mut inner_service = self.inner.clone();
        let mut deadline = self.deadline.start(&request);
        Box::pin(async move {
            // Scoped so the config `Arc` is dropped before the inner call:
            // to avoid holding that config version for the life of a long-running stream.
            let route_decision = {
                let config = deadline.bound(router.acquire().get()).await?;
                if let Some(interceptor) = interceptor.as_ref() {
                    let (mut parts, body) = request.into_parts();
                    let ctx = PreRouteContext {
                        route_metadata: &config.metadata,
                        listener_metadata: config.listener_metadata(),
                        extensions: &parts.extensions,
                    };
                    interceptor.on_request(&mut parts.headers, &ctx);
                    request = Request::from_parts(parts, body);
                }
                let route_input = RouteInput {
                    authority: &authority,
                    path: request.uri().path(),
                    headers: request.headers(),
                };
                router.route(&route_input, &config)?
            };
            deadline.apply_route(&mut request, route_decision.max_stream_duration)?;
            request.extensions_mut().insert(route_decision);
            deadline.run(inner_service.call(request)).await
        })
    }
}

/// Tower layer for routing requests to the appropriate cluster.
#[allow(dead_code)]
pub(crate) struct XdsRoutingLayer<ResBody> {
    router: Arc<dyn Router>,
    interceptor: Option<Arc<dyn PreRouteInterceptor>>,
    authority: Arc<str>,
    deadline: DeadlinePolicy<ResBody>,
}

// Not derived: that would needlessly require `ResBody: Clone`.
impl<ResBody> Clone for XdsRoutingLayer<ResBody> {
    fn clone(&self) -> Self {
        Self {
            router: self.router.clone(),
            interceptor: self.interceptor.clone(),
            authority: self.authority.clone(),
            deadline: self.deadline,
        }
    }
}

impl<ResBody> XdsRoutingLayer<ResBody> {
    /// Creates a new `XdsRoutingLayer` with the given [`Router`], optional
    /// pre-route interceptor, authority, and call deadline policy.
    ///
    /// `authority` is the routing key matched against `VirtualHost.domains`
    /// in RDS. It should be the endpoint portion of the xDS target.
    #[allow(dead_code)]
    pub(crate) fn new(
        router: Arc<dyn Router>,
        interceptor: Option<Arc<dyn PreRouteInterceptor>>,
        authority: Arc<str>,
        deadline: DeadlinePolicy<ResBody>,
    ) -> Self {
        Self {
            router,
            interceptor,
            authority,
            deadline,
        }
    }
}

impl<S, ResBody> Layer<S> for XdsRoutingLayer<ResBody> {
    type Service = XdsRoutingService<S, ResBody>;

    fn layer(&self, service: S) -> Self::Service {
        XdsRoutingService {
            inner: service,
            router: self.router.clone(),
            interceptor: self.interceptor.clone(),
            authority: self.authority.clone(),
            deadline: self.deadline,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    use tower::ServiceExt;
    use tower::service_fn;

    /// Mock router that records the `authority` it was called with.
    struct CaptureAuthorityRouter {
        captured: Arc<Mutex<Option<String>>>,
    }

    impl Router for CaptureAuthorityRouter {
        fn acquire(&self) -> AcquiredConfig {
            AcquiredConfig::Ready(Arc::new(RoutingSnapshot::default()))
        }

        fn route(
            &self,
            input: &RouteInput<'_>,
            _config: &RoutingSnapshot,
        ) -> Result<RouteDecision, RoutingError> {
            *self.captured.lock().unwrap() = Some(input.authority.to_string());
            Ok(RouteDecision {
                cluster: "test-cluster".to_string(),
                request_hash: None,
                retry_config: None,
                max_stream_duration: None,
                cluster_ref: None,
                cluster_cds: None,
            })
        }
    }

    #[tokio::test]
    async fn matches_routes_on_the_request_path() {
        use crate::xds::cache::XdsCache;
        use crate::xds::resource::route_config::{
            PathSpecifierConfig, RouteConfig, RouteConfigAction, RouteConfigMatch,
            RouteConfigResource, VirtualHostConfig,
        };
        use crate::xds::routing::XdsRouter;

        fn prefix_route(prefix: &str, cluster: &str) -> RouteConfig {
            RouteConfig {
                hash_policies: vec![],
                match_criteria: RouteConfigMatch {
                    path_specifier: PathSpecifierConfig::Prefix(prefix.into()),
                    headers: vec![],
                    case_sensitive: true,
                    match_fraction: None,
                },
                action: RouteConfigAction::Cluster(cluster.into()),
                retry_config: None,
                max_stream_duration: None,
            }
        }

        let cache = Arc::new(XdsCache::new());
        cache.publish_route_config_for_test(Arc::new(RouteConfigResource {
            name: "rc".into(),
            virtual_hosts: vec![VirtualHostConfig {
                name: "vh".into(),
                domains: vec!["greeter.svc:50051".into()],
                // Most specific first; "/" matches anything, so picking it means
                // the real path never reached matching.
                routes: vec![
                    prefix_route("/pkg.Greeter/", "greeter-cluster"),
                    prefix_route("/", "fallback-cluster"),
                ],
            }],
            metadata: Default::default(),
        }));
        let xds_router = XdsRouter::for_test(&cache);
        while xds_router.snapshot().is_none() {
            tokio::task::yield_now().await;
        }
        let router: Arc<dyn Router> = Arc::new(xds_router);

        let captured: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
        let sink = captured.clone();
        let inner = service_fn(move |req: Request<()>| {
            let sink = sink.clone();
            async move {
                *sink.lock().unwrap() = req
                    .extensions()
                    .get::<RouteDecision>()
                    .map(|d| d.cluster.clone());
                Ok::<_, BoxError>(http::Response::new(()))
            }
        });
        let svc = XdsRoutingLayer::new(
            router,
            None,
            Arc::from("greeter.svc:50051"),
            DeadlinePolicy::headers_only(),
        )
        .layer(inner);

        // The URI a tonic-generated client produces.
        let req = Request::builder()
            .uri("/pkg.Greeter/SayHello")
            .body(())
            .unwrap();
        svc.oneshot(req).await.unwrap();

        assert_eq!(
            captured.lock().unwrap().as_deref(),
            Some("greeter-cluster"),
            "route matching did not see the request path",
        );
    }

    #[tokio::test]
    async fn interceptor_runs_when_config_arrives_late() {
        use crate::xds::cache::XdsCache;
        use crate::xds::resource::route_config::{
            PathSpecifierConfig, RouteConfig, RouteConfigAction, RouteConfigMatch,
            VirtualHostConfig,
        };
        use crate::xds::routing::XdsRouter;

        struct MarkPartition;
        impl PreRouteInterceptor for MarkPartition {
            fn on_request(&self, headers: &mut http::HeaderMap, ctx: &PreRouteContext<'_>) {
                let partition = ctx
                    .route_metadata()
                    .filter_metadata("partition")
                    .expect("interceptor ran without config metadata");
                headers.insert(
                    "x-partition",
                    http::HeaderValue::from_bytes(&partition).expect("valid header"),
                );
            }
        }

        // Start with no route config at all.
        let cache = Arc::new(XdsCache::new());
        let xds_router = XdsRouter::for_test(&cache);
        assert!(
            xds_router.snapshot().is_none(),
            "precondition: no config yet"
        );
        let router: Arc<dyn Router> = Arc::new(xds_router);

        let seen: Arc<Mutex<Vec<Option<String>>>> = Arc::new(Mutex::new(Vec::new()));
        let sink = seen.clone();
        let inner = service_fn(move |req: Request<()>| {
            let sink = sink.clone();
            async move {
                sink.lock().unwrap().push(
                    req.headers()
                        .get("x-partition")
                        .map(|v| v.to_str().expect("utf8").to_string()),
                );
                Ok::<_, BoxError>(http::Response::new(()))
            }
        });
        let svc = XdsRoutingLayer::new(
            router,
            Some(Arc::new(MarkPartition)),
            Arc::from("svc"),
            DeadlinePolicy::headers_only(),
        )
        .layer(inner);

        let call = tokio::spawn(svc.oneshot(Request::builder().uri("/pkg.S/M").body(()).unwrap()));

        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        assert!(
            seen.lock().unwrap().is_empty(),
            "request was served before any config existed",
        );

        let mut filter_metadata = std::collections::HashMap::new();
        filter_metadata.insert("partition".to_string(), bytes::Bytes::from_static(b"7"));
        cache.publish_route_config_for_test(Arc::new(RouteConfigResource {
            name: "rc".into(),
            virtual_hosts: vec![VirtualHostConfig {
                name: "vh".into(),
                domains: vec!["svc".into()],
                routes: vec![RouteConfig {
                    hash_policies: vec![],
                    match_criteria: RouteConfigMatch {
                        path_specifier: PathSpecifierConfig::Prefix("/".into()),
                        headers: vec![],
                        case_sensitive: true,
                        match_fraction: None,
                    },
                    action: RouteConfigAction::Cluster("c".into()),
                    retry_config: None,
                    max_stream_duration: None,
                }],
            }],
            metadata: RouteConfigMetadata::from_encoded(
                filter_metadata,
                std::collections::HashMap::new(),
            ),
        }));

        call.await.expect("task").expect("request");
        let seen = seen.lock().unwrap();
        assert_eq!(seen.len(), 1, "expected exactly one request to be served");
        assert_eq!(
            seen[0].as_deref(),
            Some("7"),
            "interceptor did not run for a request that predated the first config",
        );
    }

    #[tokio::test]
    async fn releases_the_route_config_before_calling_the_inner_service() {
        struct SharedConfigRouter {
            config: Arc<RoutingSnapshot>,
        }

        impl Router for SharedConfigRouter {
            fn acquire(&self) -> AcquiredConfig {
                AcquiredConfig::Ready(self.config.clone())
            }

            fn route(
                &self,
                _input: &RouteInput<'_>,
                _config: &RoutingSnapshot,
            ) -> Result<RouteDecision, RoutingError> {
                Ok(RouteDecision {
                    cluster: "c".to_string(),
                    request_hash: None,
                    retry_config: None,
                    max_stream_duration: None,
                    cluster_ref: None,
                    cluster_cds: None,
                })
            }
        }

        let config = Arc::new(RoutingSnapshot::default());
        let router: Arc<dyn Router> = Arc::new(SharedConfigRouter {
            config: config.clone(),
        });

        let baseline = Arc::strong_count(&config);

        let observed = Arc::new(Mutex::new(None));
        let sink = observed.clone();
        let probe = Arc::downgrade(&config);
        let inner = service_fn(move |_req: Request<()>| {
            let sink = sink.clone();
            let probe = probe.clone();
            async move {
                *sink.lock().unwrap() = Some(probe.strong_count());
                Ok::<_, BoxError>(http::Response::new(()))
            }
        });
        let svc = XdsRoutingLayer::new(
            router,
            None,
            Arc::from("svc"),
            DeadlinePolicy::headers_only(),
        )
        .layer(inner);

        svc.oneshot(Request::builder().uri("/pkg.S/M").body(()).unwrap())
            .await
            .expect("request");

        assert_eq!(
            observed.lock().unwrap().expect("inner service ran"),
            baseline,
            "the routing layer still held the route config while the request ran",
        );
    }

    #[tokio::test]
    async fn uses_layer_authority_regardless_of_request_uri() {
        let captured = Arc::new(Mutex::new(None));
        let router: Arc<dyn Router> = Arc::new(CaptureAuthorityRouter {
            captured: captured.clone(),
        });
        let layer = XdsRoutingLayer::new(
            router,
            None,
            Arc::from("greeter.svc:50051"),
            DeadlinePolicy::headers_only(),
        );

        let inner =
            service_fn(
                |_req: Request<()>| async move { Ok::<_, BoxError>(http::Response::new(())) },
            );
        let svc = layer.layer(inner);

        // Case 1: request with no authority on the URI (typical tonic-generated
        // client — see `tonic/src/client/grpc.rs::prepare_request`).
        let req = Request::builder()
            .uri("/pkg.Greeter/SayHello")
            .body(())
            .unwrap();
        svc.clone().oneshot(req).await.unwrap();
        assert_eq!(
            captured.lock().unwrap().as_deref(),
            Some("greeter.svc:50051"),
        );

        // Case 2: request with a different authority on the URI — the layer
        // must still use its own configured authority.
        *captured.lock().unwrap() = None;
        let req = Request::builder()
            .uri("http://other.example:443/pkg.Greeter/SayHello")
            .body(())
            .unwrap();
        svc.oneshot(req).await.unwrap();
        assert_eq!(
            captured.lock().unwrap().as_deref(),
            Some("greeter.svc:50051"),
        );
    }

    /// End-to-end check of the pre-route seam: the interceptor reads route-config
    /// metadata and injects a partition header, which the router then matches.
    #[tokio::test]
    async fn pre_route_interceptor_drives_partition_selection() {
        use crate::xds::cache::XdsCache;
        use crate::xds::resource::route_config::{
            HeaderMatchSpecifierConfig, HeaderMatcherConfig, PathSpecifierConfig, RouteConfig,
            RouteConfigAction, RouteConfigMatch, RouteConfigResource, VirtualHostConfig,
        };
        use crate::xds::routing::XdsRouter;
        use envoy_types::pb::envoy::config::core::v3::Metadata;
        use envoy_types::pb::google::protobuf::{Any, Struct};

        fn partition_route(partition: i64, cluster: &str) -> RouteConfig {
            RouteConfig {
                hash_policies: vec![],
                match_criteria: RouteConfigMatch {
                    path_specifier: PathSpecifierConfig::Prefix("/".into()),
                    headers: vec![HeaderMatcherConfig {
                        name: "x-partition".into(),
                        match_specifier: HeaderMatchSpecifierConfig::Range {
                            start: partition,
                            end: partition + 1,
                        },
                        invert_match: false,
                    }],
                    case_sensitive: true,
                    match_fraction: None,
                },
                action: RouteConfigAction::Cluster(cluster.into()),
                retry_config: None,
                max_stream_duration: None,
            }
        }

        // Config carries both untyped and typed metadata the interceptor sees.
        let mut filter_metadata = std::collections::HashMap::new();
        filter_metadata.insert("partitioning".to_string(), Struct::default());
        let mut typed_filter_metadata = std::collections::HashMap::new();
        typed_filter_metadata.insert(
            "partitioning-typed".to_string(),
            Any {
                type_url: "type.example/Partitioning".to_string(),
                value: vec![1, 2, 3],
            },
        );
        let metadata = RouteConfigMetadata::from_proto(Metadata {
            filter_metadata,
            typed_filter_metadata,
        });

        let cache = Arc::new(XdsCache::new());
        cache.publish_route_config_for_test(Arc::new(RouteConfigResource {
            name: "rc".into(),
            virtual_hosts: vec![VirtualHostConfig {
                name: "vh".into(),
                domains: vec!["*".into()],
                routes: vec![
                    partition_route(1, "cluster-p1"),
                    partition_route(2, "cluster-p2"),
                ],
            }],
            metadata,
        }));
        let router: Arc<dyn Router> = Arc::new(XdsRouter::for_test(&cache));
        tokio::task::yield_now().await;

        /// Reads the `hint` header, verifies metadata delivery, and injects the
        /// partition header the router selects on.
        struct PartitionInterceptor;
        impl PreRouteInterceptor for PartitionInterceptor {
            fn on_request(&self, headers: &mut http::HeaderMap, ctx: &PreRouteContext<'_>) {
                let metadata = ctx.route_metadata();
                assert!(
                    metadata.filter_metadata("partitioning").is_some(),
                    "interceptor must see the untyped metadata",
                );
                let typed = metadata
                    .typed_filter_metadata("partitioning-typed")
                    .expect("interceptor must see the typed metadata");
                assert_eq!(typed.type_url, "type.example/Partitioning");
                assert_eq!(typed.value.as_ref(), [1, 2, 3]);
                let partition = match headers.get("hint").and_then(|v| v.to_str().ok()) {
                    Some("a") => "1",
                    _ => "2",
                };
                headers.insert("x-partition", partition.parse().unwrap());
            }
        }

        let captured: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
        let terminal = {
            let captured = captured.clone();
            service_fn(move |req: Request<()>| {
                let captured = captured.clone();
                async move {
                    let cluster = req
                        .extensions()
                        .get::<RouteDecision>()
                        .map(|d| d.cluster.clone());
                    *captured.lock().unwrap() = cluster;
                    Ok::<_, BoxError>(http::Response::new(()))
                }
            })
        };

        let interceptor: Arc<dyn PreRouteInterceptor> = Arc::new(PartitionInterceptor);
        let svc = XdsRoutingLayer::new(
            router,
            Some(interceptor),
            Arc::from("svc"),
            DeadlinePolicy::headers_only(),
        )
        .layer(terminal);

        // hint "a" -> partition 1 -> cluster-p1
        let req = Request::builder().header("hint", "a").body(()).unwrap();
        svc.clone().oneshot(req).await.unwrap();
        assert_eq!(captured.lock().unwrap().as_deref(), Some("cluster-p1"));

        // hint "b" -> partition 2 -> cluster-p2
        let req = Request::builder().header("hint", "b").body(()).unwrap();
        svc.oneshot(req).await.unwrap();
        assert_eq!(captured.lock().unwrap().as_deref(), Some("cluster-p2"));
    }

    #[tokio::test]
    async fn pre_route_interceptor_receives_metadata_and_extensions() {
        use std::sync::Mutex;

        use bytes::Bytes;
        use tower::{Layer as _, ServiceExt as _, service_fn};

        use crate::client::deadline::DeadlinePolicy;
        use crate::xds::cache::{XdsCache, XdsConfig};
        use crate::xds::resource::route_config::{
            HeaderMatchSpecifierConfig, HeaderMatcherConfig, ListenerMetadata, PathSpecifierConfig,
            RouteConfig, RouteConfigAction, RouteConfigMatch, RouteConfigMetadata,
            RouteConfigResource, VirtualHostConfig,
        };
        use crate::xds::resource::string_matcher::StringMatcher;
        use crate::xds::routing::XdsRouter;

        #[derive(Clone, Debug, PartialEq, Eq)]
        struct PartitionHint(&'static str);

        let empty_r = RouteConfigMetadata::default();
        let empty_l = ListenerMetadata::default();
        let mut exts = http::Extensions::new();
        exts.insert(PartitionHint("unit"));
        let unit_ctx = PreRouteContext::new(&empty_r, &empty_l, &exts);
        assert!(unit_ctx.route_metadata().is_empty());
        assert!(unit_ctx.listener_metadata().is_empty());
        assert_eq!(
            unit_ctx.extensions().get::<PartitionHint>(),
            Some(&PartitionHint("unit"))
        );

        let rc = Arc::new(RouteConfigResource {
            name: "rc".into(),
            virtual_hosts: vec![VirtualHostConfig {
                name: "vh".into(),
                domains: vec!["*".into()],
                routes: vec![
                    RouteConfig {
                        match_criteria: RouteConfigMatch {
                            path_specifier: PathSpecifierConfig::Prefix("/".into()),
                            headers: vec![HeaderMatcherConfig {
                                name: "x-partition".into(),
                                match_specifier: HeaderMatchSpecifierConfig::String(
                                    StringMatcher::Exact {
                                        value: "p2".into(),
                                        ignore_case: false,
                                    },
                                ),
                                invert_match: false,
                            }],
                            case_sensitive: true,
                            match_fraction: None,
                        },
                        action: RouteConfigAction::Cluster("cluster-p2".into()),
                        hash_policies: vec![],
                        retry_config: None,
                        max_stream_duration: None,
                    },
                    RouteConfig {
                        match_criteria: RouteConfigMatch {
                            path_specifier: PathSpecifierConfig::Prefix("/".into()),
                            headers: vec![],
                            case_sensitive: true,
                            match_fraction: None,
                        },
                        action: RouteConfigAction::Cluster("cluster-default".into()),
                        hash_policies: vec![],
                        retry_config: None,
                        max_stream_duration: None,
                    },
                ],
            }],
            metadata: RouteConfigMetadata::from_encoded(
                HashMap::from([("route.ns".into(), Bytes::from_static(b"r1"))]),
                HashMap::new(),
            ),
        });

        let publish = |cache: &XdsCache, listener_val: &'static [u8]| {
            cache.publish(Arc::new(XdsConfig {
                route_config: Arc::clone(&rc),
                listener_metadata: Arc::new(ListenerMetadata::from_encoded(
                    HashMap::from([("listener.ns".into(), Bytes::from_static(listener_val))]),
                    HashMap::new(),
                )),
                virtual_host_index: 0,
                clusters: HashMap::new(),
            }));
        };

        let cache = Arc::new(XdsCache::new());
        publish(&cache, b"l1");
        let router: Arc<dyn Router> = Arc::new(XdsRouter::for_test(&cache));
        tokio::task::yield_now().await;

        type ObservedMeta = Arc<Mutex<Vec<(Option<Bytes>, Option<Bytes>)>>>;
        let observed: ObservedMeta = Arc::new(Mutex::new(Vec::new()));
        struct InspectAndTag(ObservedMeta);
        impl PreRouteInterceptor for InspectAndTag {
            fn on_request(&self, headers: &mut http::HeaderMap, ctx: &PreRouteContext<'_>) {
                self.0.lock().unwrap().push((
                    ctx.route_metadata().filter_metadata("route.ns"),
                    ctx.listener_metadata().filter_metadata("listener.ns"),
                ));
                if let Some(hint) = ctx.extensions().get::<PartitionHint>() {
                    headers.insert("x-partition", hint.0.parse().unwrap());
                }
            }
        }

        let captured = Arc::new(Mutex::new(None));
        let captured_inner = Arc::clone(&captured);
        let svc = XdsRoutingLayer::new(
            router,
            Some(Arc::new(InspectAndTag(Arc::clone(&observed)))),
            Arc::from("svc"),
            DeadlinePolicy::headers_only(),
        )
        .layer(service_fn(move |req: Request<()>| {
            let decision = req.extensions().get::<RouteDecision>().unwrap().clone();
            let hint = req.extensions().get::<PartitionHint>().cloned();
            *captured_inner.lock().unwrap() = Some((decision.cluster, hint));
            async { Ok::<_, BoxError>(http::Response::new(())) }
        }));

        let mut req = Request::new(());
        req.extensions_mut().insert(PartitionHint("p2"));
        svc.clone().oneshot(req).await.unwrap();
        assert_eq!(
            *captured.lock().unwrap(),
            Some(("cluster-p2".to_string(), Some(PartitionHint("p2"))))
        );

        // Listener-metadata-only update propagates to subsequent requests.
        publish(&cache, b"l2");
        tokio::task::yield_now().await;
        svc.oneshot(Request::new(())).await.unwrap();
        assert_eq!(
            *captured.lock().unwrap(),
            Some(("cluster-default".to_string(), None))
        );

        let seen = observed.lock().unwrap();
        assert_eq!(
            seen.iter()
                .map(|(r, l)| (r.as_deref(), l.as_deref()))
                .collect::<Vec<_>>(),
            vec![
                (Some(&b"r1"[..]), Some(&b"l1"[..])),
                (Some(&b"r1"[..]), Some(&b"l2"[..])),
            ]
        );
    }
}
