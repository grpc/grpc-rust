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
//! [`EndpointManager::discover_endpoints`] connects new endpoints for Tower.
//! [`discover_addresses`] also reports weight-only changes for the xDS balancer,
//! which owns its connections.

use std::collections::HashMap;
use std::sync::Arc;

use tower::BoxError;
use tower::discover::Change;

use crate::client::endpoint::{Connector, EndpointAddress, XdsEndpoint};
use crate::client::lb::BoxDiscover;
use crate::common::async_util::TaskStream;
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
        mut watch: CacheWatch<Arc<EndpointsResource>>,
    ) -> BoxDiscover<EndpointAddress, S> {
        let connector = self.connector.clone();
        Box::pin(TaskStream::spawn(
            ENDPOINT_CHANNEL_CAPACITY,
            move |tx| async move {
                let mut diff = EndpointDiff::default();
                while let Some(snapshot) = watch.next().await {
                    for update in diff.update(&snapshot) {
                        let change = match update {
                            EndpointUpdate::Upsert(endpoint, _) => Change::Insert(
                                endpoint.address().clone(),
                                connector.connect(&endpoint).await,
                            ),
                            EndpointUpdate::Remove(addr) => Change::Remove(addr),
                            EndpointUpdate::Weight(..) => continue,
                        };
                        if tx.send(Ok(change)).await.is_err() {
                            return;
                        }
                    }
                }
            },
        ))
    }
}

/// A change to transport identity or to picker metadata in one EDS snapshot.
#[derive(Debug)]
pub(crate) enum EndpointUpdate {
    Upsert(Arc<XdsEndpoint>, u32),
    Weight(EndpointAddress, u32),
    Remove(EndpointAddress),
}

/// Returns unconnected endpoints and weight changes for the xDS balancer.
pub(crate) fn discover_addresses(
    mut watch: CacheWatch<Arc<EndpointsResource>>,
) -> TaskStream<Result<Vec<EndpointUpdate>, BoxError>> {
    // Queue whole deltas so a picker never observes half of a reweight.
    TaskStream::spawn(1, move |tx| async move {
        let mut diff = EndpointDiff::default();
        while let Some(snapshot) = watch.next().await {
            let updates = diff.update(&snapshot);
            if !updates.is_empty() && tx.send(Ok(updates)).await.is_err() {
                return;
            }
        }
    })
}

#[derive(Default)]
struct EndpointDiff {
    active: HashMap<EndpointAddress, (Arc<XdsEndpoint>, u32)>,
}

impl EndpointDiff {
    fn update(&mut self, endpoints: &EndpointsResource) -> Vec<EndpointUpdate> {
        let latest: HashMap<_, _> = endpoints
            .unique_healthy_endpoints()
            .map(|e| {
                (
                    e.endpoint.address().clone(),
                    (e.endpoint.clone(), e.load_balancing_weight),
                )
            })
            .collect();
        let mut previous = std::mem::replace(&mut self.active, latest);
        let mut updates = Vec::new();
        for (addr, (endpoint, weight)) in &self.active {
            match previous.remove(addr) {
                Some((old, old_weight)) if old == *endpoint => {
                    if old_weight != *weight {
                        updates.push(EndpointUpdate::Weight(addr.clone(), *weight));
                    }
                }
                _ => updates.push(EndpointUpdate::Upsert(endpoint.clone(), *weight)),
            }
        }
        updates.extend(previous.into_keys().map(EndpointUpdate::Remove));
        updates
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
    async fn weight_only_update_emits_no_tower_change() {
        let endpoints = || make_endpoints("c1", &[("10.0.0.1", 8080)]);
        let (tx, watch) = CacheWatch::channel(Some(endpoints()));
        let mut stream = EndpointManager::new(test_connector()).discover_endpoints(watch);
        assert!(matches!(stream.next().await, Some(Ok(Change::Insert(..)))));

        let mut reweighted = endpoints();
        Arc::get_mut(&mut reweighted).unwrap().localities[0].endpoints[0].load_balancing_weight = 2;
        tx.send(reweighted);
        drop(tx);
        assert!(
            tokio::time::timeout(Duration::from_secs(1), stream.next())
                .await
                .expect("watch closed")
                .is_none()
        );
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

    /// A connector sees every field of the endpoint, and a change to any
    /// field but the primary address reconnects under the same key.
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
