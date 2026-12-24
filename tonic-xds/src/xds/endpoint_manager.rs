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

//! Converts snapshot-based endpoint watch updates into incremental
//! [`Change`] streams for Tower's load balancing infrastructure.
//!
//! [`XdsRouter`](crate::xds::routing::XdsRouter) fans per-cluster
//! [`EndpointsResource`] snapshots out on [`CacheWatch`] channels; this module
//! diffs consecutive snapshots and produces `Change::Insert` / `Change::Remove`
//! events that Tower's P2C balancer (or any other `Discover`-based balancer)
//! can consume.
//!
//! Two flavours share one diff loop, differing only in what an added endpoint
//! is turned into: [`EndpointManager::discover_endpoints`] connects it through
//! a [`Connector`], while [`discover_addresses`] emits a bare [`IdleChannel`]
//! for balancers that own the connection lifecycle themselves.

use std::collections::HashMap;
use std::sync::Arc;

use tokio::sync::mpsc;
use tower::BoxError;
use tower::discover::Change;

use crate::client::endpoint::{Connector, EndpointAddress, XdsEndpoint};
use crate::client::lb::BoxDiscover;
use crate::client::loadbalance::channel_state::IdleChannel;
use crate::common::async_util::{BoxFuture, TaskStream};
use crate::xds::cache::CacheWatch;
use crate::xds::resource::EndpointsResource;

/// Buffer capacity for the endpoint change channel between the diff loop
/// and Tower's load balancer.
const ENDPOINT_CHANNEL_CAPACITY: usize = 64;

/// Converts endpoint cache watches into incremental [`Change`] streams.
///
/// `EndpointManager` is a pure diff-and-connect component: the caller
/// (typically `XdsClusterDiscovery`) passes the cluster's endpoint
/// [`CacheWatch`] from [`ClusterWatches`](crate::xds::cache::ClusterWatches),
/// plus the [`Connector`] used to establish each newly-discovered endpoint.
/// Keeping the connector current across CDS updates is the connector's own
/// concern (see [`ClusterConnector`](crate::xds::connector::ClusterConnector)).
pub(crate) struct EndpointManager<S: Send + 'static> {
    connector: Arc<dyn Connector<Service = S> + Send + Sync>,
}

impl<S: Send + 'static> EndpointManager<S> {
    pub(crate) fn new(connector: Arc<dyn Connector<Service = S> + Send + Sync>) -> Self {
        Self { connector }
    }

    /// Returns a stream of endpoint changes for the given cache watch.
    ///
    /// Diffs each snapshot against the previous set of healthy endpoints,
    /// emitting `Change::Insert` for new or changed endpoints and
    /// `Change::Remove` for removed ones.
    ///
    /// Each inserted endpoint is connected through the [`Connector`], so it
    /// reaches the balancer already established. A CDS update therefore only
    /// reaches endpoints discovered after it: channels already handed out keep
    /// the connection (and any TLS session) they were created with.
    pub(crate) fn discover_endpoints(
        &self,
        watch: CacheWatch<Arc<EndpointsResource>>,
    ) -> BoxDiscover<EndpointAddress, S> {
        let connector = self.connector.clone();
        spawn_diff_loop(watch, move |endpoint| connector.connect(endpoint))
    }
}

/// Returns a stream of endpoint changes carrying unconnected endpoints.
///
/// Each added endpoint is emitted as an [`IdleChannel`] — the initial state of
/// the load balancer's channel state machine — without connecting. For
/// balancers that drive connect / eject / reconnect themselves and so need the
/// endpoint rather than a live channel.
pub(crate) fn discover_addresses(
    watch: CacheWatch<Arc<EndpointsResource>>,
) -> BoxDiscover<EndpointAddress, IdleChannel> {
    spawn_diff_loop(watch, |endpoint| {
        let channel = IdleChannel::from(Arc::clone(endpoint));
        Box::pin(async move { channel })
    })
}

/// Spawns the shared diff loop and returns the change stream it feeds.
///
/// The spawned task exits when the `CacheWatch` closes
/// (when the router drops the cluster's watch sender), which ends the stream,
/// and is aborted when the stream is dropped.
fn spawn_diff_loop<S, F>(
    watch: CacheWatch<Arc<EndpointsResource>>,
    make_service: F,
) -> BoxDiscover<EndpointAddress, S>
where
    S: Send + 'static,
    F: Fn(&Arc<XdsEndpoint>) -> BoxFuture<S> + Send + 'static,
{
    Box::pin(TaskStream::spawn(ENDPOINT_CHANNEL_CAPACITY, |tx| {
        diff_loop(watch, make_service, tx)
    }))
}

/// Background task: watches endpoint snapshots and emits incremental changes.
///
/// Each time a new [`EndpointsResource`] arrives on the watch, we diff
/// `unique_healthy_endpoints()` against the previous snapshot, keyed by primary
/// address, and emit `Insert` for new endpoints followed by `Remove` for gone
/// ones. An endpoint whose primary address is unchanged but whose additional
/// addresses or hostname changed is re-emitted as an `Insert` under the same
/// key, which the balancers treat as replacing the service there, so the
/// connector sees the updated endpoint.
async fn diff_loop<S, F>(
    mut watch: CacheWatch<Arc<EndpointsResource>>,
    make_service: F,
    tx: mpsc::Sender<Result<Change<EndpointAddress, S>, BoxError>>,
) where
    S: Send + 'static,
    F: Fn(&Arc<XdsEndpoint>) -> BoxFuture<S>,
{
    let mut active: HashMap<EndpointAddress, Arc<XdsEndpoint>> = HashMap::new();

    while let Some(endpoints) = watch.next().await {
        let latest: HashMap<EndpointAddress, Arc<XdsEndpoint>> = endpoints
            .unique_healthy_endpoints()
            .map(|ep| (ep.address().clone(), Arc::clone(ep)))
            .collect();

        for (addr, endpoint) in &latest {
            if active.get(addr) == Some(endpoint) {
                continue;
            }
            let svc = make_service(endpoint).await;
            if tx
                .send(Ok(Change::Insert(addr.clone(), svc)))
                .await
                .is_err()
            {
                return;
            }
        }

        for removed in active.keys().filter(|addr| !latest.contains_key(*addr)) {
            if tx.send(Ok(Change::Remove(removed.clone()))).await.is_err() {
                return;
            }
        }

        active = latest;
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::common::async_util::BoxFuture;
    use crate::xds::resource::endpoints::{HealthStatus, LocalityEndpoints, ResolvedEndpoint};
    use tokio::sync::oneshot::{self, error::TryRecvError};
    use tokio_stream::StreamExt;

    /// Test [`Connector`] whose `Service` is a `String` describing the
    /// endpoint it was asked to connect: every address, then the hostname.
    struct StringConnector;

    impl Connector for StringConnector {
        type Service = String;
        fn connect(&self, endpoint: &XdsEndpoint) -> BoxFuture<Self::Service> {
            let addrs: Vec<String> = endpoint.addresses().map(ToString::to_string).collect();
            let s = match endpoint.hostname() {
                Some(hostname) => format!("{} ({hostname})", addrs.join(",")),
                None => addrs.join(","),
            };
            Box::pin(async move { s })
        }
    }

    fn test_connector() -> Arc<dyn Connector<Service = String> + Send + Sync> {
        Arc::new(StringConnector)
    }

    /// A [`StringConnector`] that holds a sender only to drop it, which tells
    /// the receiver that the last holder of this connector is gone.
    struct ProbeConnector {
        _dropped: oneshot::Sender<()>,
    }

    impl Connector for ProbeConnector {
        type Service = String;
        fn connect(&self, endpoint: &XdsEndpoint) -> BoxFuture<Self::Service> {
            StringConnector.connect(endpoint)
        }
    }

    fn make_endpoints(cluster: &str, addrs: &[(&str, u16)]) -> Arc<EndpointsResource> {
        Arc::new(EndpointsResource {
            cluster_name: cluster.to_string(),
            localities: vec![LocalityEndpoints {
                locality: None,
                endpoints: addrs
                    .iter()
                    .map(|(host, port)| ResolvedEndpoint {
                        endpoint: Arc::new(EndpointAddress::new(*host, *port).into()),
                        health_status: HealthStatus::Healthy,
                        load_balancing_weight: 1,
                    })
                    .collect(),
                load_balancing_weight: 100,
                priority: 0,
            }],
        })
    }

    /// A single-endpoint resource for `10.0.0.1:8080` with the given extras.
    fn make_single_endpoint(
        additional: &[&str],
        hostname: Option<&str>,
        health_status: HealthStatus,
    ) -> Arc<EndpointsResource> {
        Arc::new(EndpointsResource {
            cluster_name: "c1".to_string(),
            localities: vec![LocalityEndpoints {
                locality: None,
                endpoints: vec![ResolvedEndpoint {
                    endpoint: Arc::new(
                        XdsEndpoint::new(EndpointAddress::new("10.0.0.1", 8080))
                            .with_additional_addresses(
                                additional
                                    .iter()
                                    .map(|host| EndpointAddress::new(*host, 8080)),
                            )
                            .with_hostname(hostname.unwrap_or_default()),
                    ),
                    health_status,
                    load_balancing_weight: 1,
                }],
                load_balancing_weight: 100,
                priority: 0,
            }],
        })
    }

    #[tokio::test]
    async fn initial_endpoints_emitted_as_inserts() {
        let manager = EndpointManager::new(test_connector());
        let (_tx, watch) = CacheWatch::channel(Some(make_endpoints(
            "c1",
            &[("10.0.0.1", 8080), ("10.0.0.2", 8080)],
        )));

        let mut stream = manager.discover_endpoints(watch);

        let mut addrs: Vec<String> = Vec::new();
        for _ in 0..2 {
            match stream.next().await.unwrap().unwrap() {
                Change::Insert(addr, _svc) => addrs.push(addr.to_string()),
                Change::Remove(_) => panic!("expected Insert"),
            }
        }
        addrs.sort();
        assert_eq!(addrs, vec!["10.0.0.1:8080", "10.0.0.2:8080"]);
    }

    #[tokio::test]
    async fn added_endpoint_emits_insert() {
        let manager = EndpointManager::new(test_connector());
        let (tx, watch) = CacheWatch::channel(Some(make_endpoints("c1", &[("10.0.0.1", 8080)])));

        let mut stream = manager.discover_endpoints(watch);
        let _ = stream.next().await; // consume initial

        tx.send(make_endpoints(
            "c1",
            &[("10.0.0.1", 8080), ("10.0.0.2", 8080)],
        ));

        match stream.next().await.unwrap().unwrap() {
            Change::Insert(addr, _) => assert_eq!(addr.to_string(), "10.0.0.2:8080"),
            Change::Remove(_) => panic!("expected Insert for new endpoint"),
        }
    }

    #[tokio::test]
    async fn removed_endpoint_emits_remove() {
        let manager = EndpointManager::new(test_connector());
        let (tx, watch) = CacheWatch::channel(Some(make_endpoints(
            "c1",
            &[("10.0.0.1", 8080), ("10.0.0.2", 8080)],
        )));

        let mut stream = manager.discover_endpoints(watch);
        // Consume 2 initial inserts.
        let _ = stream.next().await;
        let _ = stream.next().await;

        // Shrink to one endpoint.
        tx.send(make_endpoints("c1", &[("10.0.0.1", 8080)]));

        match stream.next().await.unwrap().unwrap() {
            Change::Remove(addr) => assert_eq!(addr.to_string(), "10.0.0.2:8080"),
            Change::Insert(..) => panic!("expected Remove"),
        }
    }

    #[tokio::test]
    async fn unhealthy_endpoint_removed() {
        let manager = EndpointManager::new(test_connector());
        let (tx, watch) = CacheWatch::channel(Some(make_endpoints("c1", &[("10.0.0.1", 8080)])));

        let mut stream = manager.discover_endpoints(watch);
        let _ = stream.next().await; // consume initial insert

        let unhealthy = Arc::new(EndpointsResource {
            cluster_name: "c1".to_string(),
            localities: vec![LocalityEndpoints {
                locality: None,
                endpoints: vec![ResolvedEndpoint {
                    endpoint: Arc::new(EndpointAddress::new("10.0.0.1", 8080).into()),
                    health_status: HealthStatus::Unhealthy,
                    load_balancing_weight: 1,
                }],
                load_balancing_weight: 100,
                priority: 0,
            }],
        });
        tx.send(unhealthy);

        match stream.next().await.unwrap().unwrap() {
            Change::Remove(addr) => assert_eq!(addr.to_string(), "10.0.0.1:8080"),
            Change::Insert(..) => panic!("expected Remove for unhealthy endpoint"),
        }
    }

    #[tokio::test]
    async fn watch_closed_closes_stream() {
        let manager = EndpointManager::new(test_connector());
        let (tx, watch) = CacheWatch::channel(Some(make_endpoints("c1", &[("10.0.0.1", 8080)])));

        let mut stream = manager.discover_endpoints(watch);
        let _ = stream.next().await; // consume initial

        drop(tx);

        assert!(stream.next().await.is_none());
    }

    #[tokio::test]
    async fn dropping_stream_stops_diff_loop() {
        let (dropped, mut loop_stopped) = oneshot::channel();
        let (_tx, watch) = CacheWatch::channel(Some(make_endpoints("c1", &[("10.0.0.1", 8080)])));

        let mut stream = EndpointManager::new(Arc::new(ProbeConnector { _dropped: dropped }))
            .discover_endpoints(watch);
        let _ = stream.next().await; // consume initial
        assert_eq!(
            loop_stopped.try_recv(),
            Err(TryRecvError::Empty),
            "held by the diff loop"
        );

        // `_tx` stays open, so only dropping `stream` can stop the loop.
        drop(stream);
        let stopped = tokio::time::timeout(Duration::from_secs(1), loop_stopped).await;
        assert!(stopped.is_ok(), "diff loop outlived its stream");
    }

    #[tokio::test]
    async fn multiple_clusters_independent() {
        let manager = EndpointManager::new(test_connector());
        let (_tx1, w1) = CacheWatch::channel(Some(make_endpoints("c1", &[("10.0.0.1", 8080)])));
        let (_tx2, w2) = CacheWatch::channel(Some(make_endpoints("c2", &[("10.0.0.2", 9090)])));

        let mut s1 = manager.discover_endpoints(w1);
        let mut s2 = manager.discover_endpoints(w2);

        match s1.next().await.unwrap().unwrap() {
            Change::Insert(addr, _) => assert_eq!(addr.to_string(), "10.0.0.1:8080"),
            _ => panic!("expected Insert"),
        }
        match s2.next().await.unwrap().unwrap() {
            Change::Insert(addr, _) => assert_eq!(addr.to_string(), "10.0.0.2:9090"),
            _ => panic!("expected Insert"),
        }
    }

    #[tokio::test]
    async fn endpoint_swap_emits_insert_then_remove() {
        let manager = EndpointManager::new(test_connector());
        let (tx, watch) = CacheWatch::channel(Some(make_endpoints("c1", &[("10.0.0.1", 8080)])));

        let mut stream = manager.discover_endpoints(watch);
        let _ = stream.next().await; // consume initial

        tx.send(make_endpoints("c1", &[("10.0.0.2", 8080)]));

        let mut saw_remove = false;
        let mut saw_insert = false;
        for _ in 0..2 {
            match stream.next().await.unwrap().unwrap() {
                Change::Remove(addr) => {
                    assert_eq!(addr.to_string(), "10.0.0.1:8080");
                    saw_remove = true;
                }
                Change::Insert(addr, _) => {
                    assert_eq!(addr.to_string(), "10.0.0.2:8080");
                    saw_insert = true;
                }
            }
        }
        assert!(saw_remove, "should have removed old endpoint");
        assert!(saw_insert, "should have inserted new endpoint");
    }

    #[tokio::test]
    async fn metadata_or_weight_change_does_not_reconnect() {
        use envoy_types::pb::envoy::config::core::v3::Metadata;
        use envoy_types::pb::google::protobuf::{Struct, UInt32Value};
        use xds_client::Resource;
        use xds_test_util::config::build_cla;

        let mut cla = build_cla("c1", &[("10.0.0.1".into(), 8080)]);
        let initial = Arc::new(EndpointsResource::validate(cla.clone()).unwrap());
        let mut reweighted = cla.clone();
        reweighted.endpoints[0].lb_endpoints[0].load_balancing_weight =
            Some(UInt32Value { value: 7 });
        cla.endpoints[0].lb_endpoints[0].metadata = Some(Metadata {
            filter_metadata: [("envoy.lb".into(), Struct::default())].into(),
            ..Default::default()
        });

        for update in [cla, reweighted] {
            let (tx, watch) = CacheWatch::channel(Some(Arc::clone(&initial)));
            let mut stream = EndpointManager::new(test_connector()).discover_endpoints(watch);
            tokio::time::timeout(Duration::from_secs(1), async {
                assert!(matches!(
                    stream.next().await,
                    Some(Ok(Change::Insert(_, svc))) if svc == "10.0.0.1:8080"
                ));
                tx.send(Arc::new(EndpointsResource::validate(update).unwrap()));
                // The watch delivers its final unseen value before closing.
                drop(tx);
                assert!(stream.next().await.is_none(), "unexpected transport change");
            })
            .await
            .unwrap();
        }
    }

    /// A change to the additional addresses or hostname reconnects under
    /// the same primary address.
    #[tokio::test]
    async fn changed_endpoint_reinserted_under_same_key() {
        let manager = EndpointManager::new(test_connector());
        let (tx, watch) =
            CacheWatch::channel(Some(make_single_endpoint(&[], None, HealthStatus::Healthy)));
        let mut stream = manager.discover_endpoints(watch);
        match stream.next().await.unwrap().unwrap() {
            Change::Insert(_, svc) => assert_eq!(svc, "10.0.0.1:8080"),
            Change::Remove(_) => panic!("expected Insert"),
        }

        let updates = [
            (
                make_single_endpoint(&["2001:db8::1"], None, HealthStatus::Healthy),
                "10.0.0.1:8080,[2001:db8::1]:8080",
            ),
            (
                make_single_endpoint(&["2001:db8::1"], Some("backend-1"), HealthStatus::Healthy),
                "10.0.0.1:8080,[2001:db8::1]:8080 (backend-1)",
            ),
        ];
        for (update, expected) in updates {
            tx.send(update);
            match stream.next().await.unwrap().unwrap() {
                Change::Insert(addr, svc) => {
                    assert_eq!(addr, EndpointAddress::new("10.0.0.1", 8080));
                    assert_eq!(svc, expected);
                }
                Change::Remove(_) => panic!("expected Insert for changed endpoint"),
            }
        }
    }

    /// Re-delivering an endpoint with the same addresses and hostname, even
    /// under a different usable health status, does not reconnect it.
    #[tokio::test]
    async fn unchanged_endpoint_not_reinserted() {
        let manager = EndpointManager::new(test_connector());
        let (tx, watch) = CacheWatch::channel(Some(make_single_endpoint(
            &["2001:db8::1"],
            Some("backend-1"),
            HealthStatus::Healthy,
        )));
        let mut stream = manager.discover_endpoints(watch);
        let _ = stream.next().await; // consume initial

        tx.send(make_single_endpoint(
            &["2001:db8::1"],
            Some("backend-1"),
            HealthStatus::Unknown,
        ));
        // `CacheWatch` wraps a watch channel, so let the diff loop see the
        // re-delivery before the next update would coalesce it away.
        for _ in 0..10 {
            tokio::task::yield_now().await;
        }
        // A later, real change must be the next item: nothing was emitted for
        // the re-delivery.
        tx.send(make_endpoints("c1", &[("10.0.0.2", 8080)]));

        let mut changes = Vec::new();
        for _ in 0..2 {
            changes.push(match stream.next().await.unwrap().unwrap() {
                Change::Insert(addr, _) => format!("insert {addr}"),
                Change::Remove(addr) => format!("remove {addr}"),
            });
        }
        assert_eq!(changes, ["insert 10.0.0.2:8080", "remove 10.0.0.1:8080"]);
    }
}
