/*
 *
 * Copyright 2026 gRPC authors.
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

//! [`ClusterChannelFactory`] backed by the in-crate [`LoadBalancer`].
//!
//! The counterpart to
//! [`TowerP2cClusterChannelFactory`](crate::client::lb::TowerP2cClusterChannelFactory).
//! Where that one hands Tower's balancer a stream of already-connected
//! endpoints, this one keeps discovery and connection separate: the balancer
//! receives unconnected endpoints plus a [`Connector`](crate::client::endpoint::Connector),
//! so it owns the connect / eject / reconnect lifecycle that outlier detection
//! depends on.

use std::sync::Arc;

use tower::{BoxError, Service, load::Load};

use crate::client::cluster::{ClusterChannel, ClusterChannelFactory, ConnectSignal};
use crate::client::endpoint::MakeConnector;
use crate::client::loadbalance::adapter::ClusterChannelAdapter;
use crate::client::loadbalance::channel_state::ReadyChannel;
use crate::client::loadbalance::loadbalancer::LoadBalancer;
use crate::client::loadbalance::outcome::{OutcomeClassifier, OutcomeSource};
use crate::client::loadbalance::pickers::ChannelPicker;
use crate::client::loadbalance::pickers::lb_policy::LbPolicyPicker;
use crate::xds::cache::ClusterWatches;
#[cfg(feature = "_tls-any")]
use crate::xds::cert_provider::CertProviderRegistry;
use crate::xds::connector::ClusterConnector;
use crate::xds::endpoint_manager::discover_addresses;

/// Builds one [`LoadBalancer`] per cluster, fed by per-cluster [`ClusterWatches`].
pub(crate) struct XdsLbClusterChannelFactory<MC> {
    make_connector: Arc<MC>,
    /// Transport-specific mapping of call results to outlier-detection
    /// verdicts; gRPC and plain-HTTP channels supply different ones.
    outcome_classifier: Arc<dyn OutcomeClassifier>,
    #[cfg(feature = "_tls-any")]
    cert_registry: Arc<CertProviderRegistry>,
}

impl<MC> XdsLbClusterChannelFactory<MC> {
    #[cfg(feature = "_tls-any")]
    pub(crate) fn new(
        make_connector: MC,
        outcome_classifier: Arc<dyn OutcomeClassifier>,
        cert_registry: Arc<CertProviderRegistry>,
    ) -> Self {
        Self {
            make_connector: Arc::new(make_connector),
            outcome_classifier,
            cert_registry,
        }
    }

    #[cfg(not(feature = "_tls-any"))]
    pub(crate) fn new(make_connector: MC, outcome_classifier: Arc<dyn OutcomeClassifier>) -> Self {
        Self {
            make_connector: Arc::new(make_connector),
            outcome_classifier,
        }
    }
}

impl<MC, Req> ClusterChannelFactory<Req, <MC::Service as Service<Req>>::Response>
    for XdsLbClusterChannelFactory<MC>
where
    MC: MakeConnector,
    MC::Service: Service<Req> + Load + Send + 'static,
    <MC::Service as Load>::Metric: PartialOrd,
    <MC::Service as Service<Req>>::Response: Send + 'static + OutcomeSource,
    <MC::Service as Service<Req>>::Error: Into<BoxError>,
    <MC::Service as Service<Req>>::Future: Send + 'static,
    Req: Send + 'static,
{
    fn make(
        &self,
        cluster_name: &str,
        watches: ClusterWatches,
        connect: ConnectSignal,
    ) -> ClusterChannel<Req, <MC::Service as Service<Req>>::Response> {
        let connector = Arc::new(ClusterConnector::spawn(
            watches.cluster,
            cluster_name.to_string(),
            self.make_connector.clone(),
            #[cfg(feature = "_tls-any")]
            self.cert_registry.clone(),
        ));
        let outlier_detection = connector.outlier_detection();
        let lb_policy = connector.lb_policy();
        let discovery = discover_addresses(watches.endpoints);

        // CDS updates are applied in place rather than by rebuilding this
        // channel, which would drop the live connections and the ejection
        // counters shared with each `ReadyChannel`, and reconnect every
        // endpoint since a fresh discovery stream replays them as
        // `Change::Insert`s. The connector's CDS watch feeds the
        // outlier-detection config to the sweep and the load-balancing policy
        // to the picker.
        // TODO: ring-hash builds its ring from the member set, so switching to
        // it in place also needs the picker seeded via
        // `on_members_changed(&members)`.
        let picker: Arc<dyn ChannelPicker<ReadyChannel<MC::Service>, Req> + Send + Sync> =
            Arc::new(LbPolicyPicker::new(lb_policy));

        let lb = LoadBalancer::new(
            discovery,
            connector,
            picker,
            outlier_detection,
            self.outcome_classifier.clone(),
        );
        ClusterChannel::from_service(ClusterChannelAdapter::new(lb), connect)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::client::endpoint::EndpointAddress;
    use crate::client::loadbalance::outcome::GrpcOutcomeClassifier;
    use crate::testutil::grpc::{
        Greeter, HelloReply, HelloRequest, TestServer, spawn_greeter_server, spawn_plaintext_server,
    };
    use crate::xds::cluster_discovery::GrpcMakeConnector;
    use crate::xds::resource::cluster::{ClusterResource, LbPolicy};
    use crate::xds::resource::endpoints::{
        EndpointsResource, HealthStatus, LocalityEndpoints, ResolvedEndpoint,
    };
    use std::collections::HashSet;
    use std::time::Duration;
    use tokio::sync::Notify;
    use tonic::body::Body as TonicBody;
    use tonic::{Request, Response, Status};
    use tower::ServiceExt;

    const CLUSTER: &str = "test-cluster";

    /// Answers every request at once except [`ParkingGreeter::PARKED`], which
    /// it announces on `arrived` and then never answers.
    struct ParkingGreeter {
        server: &'static str,
        arrived: Arc<Notify>,
    }

    impl ParkingGreeter {
        const PARKED: &'static str = "parked";
    }

    #[tonic::async_trait]
    impl Greeter for ParkingGreeter {
        async fn say_hello(
            &self,
            req: Request<HelloRequest>,
        ) -> Result<Response<HelloReply>, Status> {
            let name = req.into_inner().name;
            if name == Self::PARKED {
                self.arrived.notify_one();
                return std::future::pending().await;
            }
            Ok(Response::new(HelloReply {
                message: format!("{}: {name}", self.server),
            }))
        }
    }

    fn plaintext_cluster() -> Arc<ClusterResource> {
        Arc::new(ClusterResource {
            name: CLUSTER.to_string(),
            eds_service_name: None,
            lb_policy: LbPolicy::RoundRobin,
            security: None,
            circuit_breaking: Default::default(),
            outlier_detection: Default::default(),
        })
    }

    fn plaintext_cluster_with(lb_policy: LbPolicy) -> Arc<ClusterResource> {
        let mut cluster = (*plaintext_cluster()).clone();
        cluster.lb_policy = lb_policy;
        Arc::new(cluster)
    }

    fn endpoints_for(servers: &[TestServer]) -> Arc<EndpointsResource> {
        Arc::new(EndpointsResource {
            cluster_name: CLUSTER.to_string(),
            localities: vec![LocalityEndpoints {
                locality: None,
                endpoints: servers
                    .iter()
                    .map(|s| ResolvedEndpoint {
                        endpoint: Arc::new(EndpointAddress::from(s.addr).into()),
                        health_status: HealthStatus::Healthy,
                        load_balancing_weight: 1,
                    })
                    .collect(),
                load_balancing_weight: 100,
                priority: 0,
            }],
        })
    }

    fn grpc_factory() -> XdsLbClusterChannelFactory<GrpcMakeConnector> {
        XdsLbClusterChannelFactory::new(
            GrpcMakeConnector::new(),
            Arc::new(GrpcOutcomeClassifier),
            #[cfg(feature = "_tls-any")]
            Arc::new(
                CertProviderRegistry::from_bootstrap(&Default::default(), Default::default())
                    .unwrap(),
            ),
        )
    }

    /// Issues `count` unary requests through `channel`, returning the set of
    /// server names that answered. The greeter replies `"{server}: {name}"`.
    async fn call_servers(
        channel: &ClusterChannel<http::Request<TonicBody>, http::Response<TonicBody>>,
        count: usize,
    ) -> HashSet<String> {
        use crate::testutil::grpc::{GreeterClient, HelloRequest};

        let mut seen = HashSet::new();
        let mut client = GreeterClient::new(channel.clone());
        for i in 0..count {
            let response = client
                .say_hello(HelloRequest {
                    name: format!("req-{i}"),
                })
                .await
                .expect("request should reach an endpoint");
            let message = response.into_inner().message;
            seen.insert(message.split(':').next().unwrap().to_string());
        }
        seen
    }

    /// Issues requests one at a time until two distinct servers have answered,
    /// returning whether that happened within `within`.
    async fn reaches_both_endpoints(
        channel: &ClusterChannel<http::Request<TonicBody>, http::Response<TonicBody>>,
        within: Duration,
    ) -> bool {
        tokio::time::timeout(within, async {
            let mut seen = HashSet::new();
            while seen.len() < 2 {
                seen.extend(call_servers(channel, 1).await);
            }
        })
        .await
        .is_ok()
    }

    #[tokio::test]
    async fn balances_requests_across_cluster_endpoints() {
        let servers = vec![
            spawn_greeter_server("server-0", None, None).await.unwrap(),
            spawn_greeter_server("server-1", None, None).await.unwrap(),
        ];

        let (_cluster_tx, _endpoints_tx, watches) =
            ClusterWatches::channel(Some(plaintext_cluster()), Some(endpoints_for(&servers)));

        let factory = grpc_factory();
        let channel: ClusterChannel<http::Request<TonicBody>, http::Response<TonicBody>> =
            factory.make(CLUSTER, watches, ConnectSignal::default());

        let seen = call_servers(&channel, 50).await;
        assert_eq!(
            seen.len(),
            2,
            "both endpoints should receive traffic, saw {seen:?}",
        );
    }

    /// CDS `lb_policy` updates reach the picker in place. With one endpoint
    /// holding an unanswered request, P2C keeps every request off it, while
    /// least-request, which samples with replacement, still picks it.
    #[tokio::test]
    async fn applies_cds_lb_policy_updates_in_place() {
        use crate::testutil::grpc::GreeterClient;

        let arrived = Arc::new(Notify::new());
        let mut servers = Vec::new();
        for server in ["server-0", "server-1"] {
            let greeter = ParkingGreeter {
                server,
                arrived: arrived.clone(),
            };
            servers.push(spawn_plaintext_server(greeter).await.unwrap());
        }

        let (cluster_tx, _endpoints_tx, watches) =
            ClusterWatches::channel(Some(plaintext_cluster()), Some(endpoints_for(&servers)));

        let factory = grpc_factory();
        let channel: ClusterChannel<http::Request<TonicBody>, http::Response<TonicBody>> =
            factory.make(CLUSTER, watches, ConnectSignal::default());

        assert!(
            reaches_both_endpoints(&channel, Duration::from_secs(5)).await,
            "both endpoints should become ready",
        );

        // Whichever endpoint receives this request counts it as in flight from
        // dispatch, and it never completes.
        let mut client = GreeterClient::new(channel.clone());
        let parked = tokio::spawn(async move {
            client
                .say_hello(HelloRequest {
                    name: ParkingGreeter::PARKED.to_string(),
                })
                .await
        });
        arrived.notified().await;

        let seen = call_servers(&channel, 100).await;
        assert_eq!(
            seen.len(),
            1,
            "p2c should steer clear of the busy endpoint, saw {seen:?}",
        );

        cluster_tx.send(plaintext_cluster_with(LbPolicy::LeastRequest(
            Default::default(),
        )));
        assert!(
            reaches_both_endpoints(&channel, Duration::from_secs(5)).await,
            "least-request should still send the busy endpoint a share",
        );

        parked.abort();
    }

    /// The balancer is handed a connector up front and only resolves it when
    /// CDS lands, so a channel built before the cluster exists must still work.
    #[tokio::test]
    async fn serves_once_cds_arrives_after_construction() {
        let servers = vec![spawn_greeter_server("late", None, None).await.unwrap()];

        let (cluster_tx, endpoints_tx, watches) = ClusterWatches::channel(None, None);
        let factory = grpc_factory();
        let mut channel: ClusterChannel<http::Request<TonicBody>, http::Response<TonicBody>> =
            factory.make(CLUSTER, watches, ConnectSignal::default());

        cluster_tx.send(plaintext_cluster());
        endpoints_tx.send(endpoints_for(&servers));

        channel.ready().await.expect("channel becomes ready");
        let seen = call_servers(&channel, 1).await;
        assert_eq!(seen, HashSet::from(["late".to_string()]));
    }
}
