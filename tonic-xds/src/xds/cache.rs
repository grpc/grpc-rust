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

//! Shared xDS configuration snapshot channel and watch primitives.
//!
//! [`XdsResourceManager`](crate::xds::resource_manager::XdsResourceManager)
//! publishes validated, self-consistent [`XdsConfig`] snapshots into
//! [`XdsCache`]. [`XdsRouter`](crate::xds::routing::XdsRouter) subscribes to
//! [`XdsCache::watch`] and fans per-cluster CDS/EDS updates out over
//! router-owned [`CacheSender`] / [`CacheWatch`] channels bundled in
//! [`ClusterWatches`]. Applications watch the same snapshots through
//! [`XdsChannel::xds_config`](crate::XdsChannel::xds_config).

use std::collections::HashMap;
use std::sync::Arc;

use tokio::sync::watch;

use crate::client::endpoint::{WeightedEndpoint, XdsEndpoint};
use crate::xds::resource::route_config::{
    ListenerMetadata, RouteConfigAction, RouteConfigMetadata, WeightedCluster,
};
use crate::xds::resource::{ClusterResource, EndpointsResource, RouteConfigResource};
use crate::xds::routing::match_route_deterministic;

/// Cluster target of a route matched by [`XdsConfig::resolve_route`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum RouteTarget<'a> {
    /// The matched route targets a single cluster.
    Cluster(&'a str),
    /// The matched route splits traffic across weighted clusters (in RDS order).
    WeightedClusters(&'a [WeightedCluster]),
}

impl<'a> RouteTarget<'a> {
    /// Returns the cluster name if the route targets a single cluster, or
    /// `None` if it splits traffic across weighted clusters.
    #[must_use]
    pub fn as_cluster(&self) -> Option<&'a str> {
        match self {
            Self::Cluster(name) => Some(name),
            Self::WeightedClusters(_) => None,
        }
    }
}

/// A resolved cluster within an [`XdsConfig`]: its CDS resource is valid and
/// its EDS resource has resolved.
///
/// Per gRFC A74, an EDS failure still resolves the cluster, with no endpoints
/// and the reason in [`resolution_note`](Self::resolution_note). RPCs routed
/// to such a cluster fail with that note.
#[derive(Clone, Debug)]
pub struct ClusterSnapshot {
    pub(crate) cluster: Arc<ClusterResource>,
    /// `None` if the EDS resource failed.
    pub(crate) endpoints: Option<Arc<EndpointsResource>>,
    /// The EDS failure and ambient errors affecting this cluster (gRFC A88).
    pub(crate) resolution_note: Option<Arc<str>>,
}

impl ClusterSnapshot {
    /// The healthy endpoints the cluster's load balancer connects to, once
    /// per address, in EDS order.
    ///
    /// `None` if the EDS resource failed; see
    /// [`resolution_note`](Self::resolution_note).
    pub fn endpoints(&self) -> Option<impl Iterator<Item = &XdsEndpoint>> {
        let endpoints = self.endpoints.as_ref()?;
        Some(
            endpoints
                .unique_healthy_endpoints()
                .map(|e| e.endpoint.as_ref()),
        )
    }

    /// Like [`endpoints`](Self::endpoints), paired with each endpoint's EDS weight.
    pub fn weighted_endpoints(&self) -> Option<impl Iterator<Item = WeightedEndpoint> + '_> {
        let endpoints = self.endpoints.as_ref()?;
        Some(
            endpoints
                .unique_healthy_endpoints()
                .map(|e| WeightedEndpoint::new(Arc::clone(&e.endpoint), e.load_balancing_weight)),
        )
    }

    /// Why [`endpoints`](Self::endpoints) is `None`, and any ambient errors
    /// (such as a rejected update, which keeps the last valid resource) of
    /// this cluster's xDS resources or the Listener and RouteConfiguration
    /// above it, joined with `"; "` (gRFC A88).
    pub fn resolution_note(&self) -> Option<&str> {
        self.resolution_note.as_deref()
    }

    /// The error RPCs routed to this cluster fail with while it has no
    /// endpoints: its resolution note.
    pub(crate) fn no_endpoints_error(&self, name: &str) -> ClusterError {
        ClusterError(
            self.resolution_note
                .clone()
                .unwrap_or_else(|| format!("cluster '{name}' has no endpoints").into()),
        )
    }

    fn ptr_eq(&self, other: &Self) -> bool {
        let endpoints_eq = match (&self.endpoints, &other.endpoints) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        Arc::ptr_eq(&self.cluster, &other.cluster)
            && endpoints_eq
            && self.resolution_note == other.resolution_note
    }
}

/// Why a cluster in an [`XdsConfig`] failed to resolve: its CDS resource
/// failed without a cached fallback.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct ClusterError(pub(crate) Arc<str>);

/// Why the xDS configuration failed to resolve: the Listener (LDS),
/// RouteConfiguration (RDS), or virtual host for the channel's authority
/// failed without a cached fallback.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct XdsConfigError(pub(crate) Arc<str>);

/// Atomic, completeness-gated snapshot of the active route configuration and
/// all clusters referenced by the matched virtual host, aligned with gRFC A74
/// `XdsConfig`.
///
/// A snapshot is published only once every referenced cluster has resolved or
/// failed.
#[derive(Clone, Debug)]
pub struct XdsConfig {
    pub(crate) route_config: Arc<RouteConfigResource>,
    pub(crate) listener_metadata: Arc<ListenerMetadata>,
    /// Index into `route_config.virtual_hosts` matching the channel's target authority.
    pub(crate) virtual_host_index: usize,
    /// Keyed by cluster name; contains an entry (`Ok` or `Err`) for every
    /// cluster referenced by the matched virtual host. Never contains pending
    /// clusters — publication is gated until every referenced cluster resolves.
    pub(crate) clusters: HashMap<String, Result<ClusterSnapshot, ClusterError>>,
}

impl XdsConfig {
    /// Every cluster the matched virtual host references, by name, in
    /// arbitrary order.
    pub fn clusters(
        &self,
    ) -> impl Iterator<Item = (&str, Result<&ClusterSnapshot, &ClusterError>)> {
        self.clusters
            .iter()
            .map(|(name, cluster)| (name.as_str(), cluster.as_ref()))
    }

    /// Resource-level `metadata` from the active LDS `Listener`.
    #[must_use]
    pub fn listener_metadata(&self) -> &ListenerMetadata {
        &self.listener_metadata
    }

    /// Resource-level `metadata` from the active RDS `RouteConfiguration`.
    #[must_use]
    pub fn route_metadata(&self) -> &RouteConfigMetadata {
        &self.route_config.metadata
    }

    /// Evaluates the active route table deterministically against `path` and
    /// `headers`, returning the matched route's cluster target without invoking
    /// any [`PreRouteInterceptor`](crate::PreRouteInterceptor).
    ///
    /// Does not randomly sample: weighted-cluster routes return all configured
    /// clusters in [`RouteTarget::WeightedClusters`], and routes gated by a
    /// `runtime_fraction` below 100% are skipped.
    #[must_use]
    pub fn resolve_route(&self, path: &str, headers: &http::HeaderMap) -> Option<RouteTarget<'_>> {
        let vh = self
            .route_config
            .virtual_hosts
            .get(self.virtual_host_index)?;
        let (_, route) = match_route_deterministic(vh, path, headers)?;
        match &route.action {
            RouteConfigAction::Cluster(name) => Some(RouteTarget::Cluster(name.as_str())),
            RouteConfigAction::WeightedClusters(clusters) => {
                Some(RouteTarget::WeightedClusters(clusters.as_slice()))
            }
        }
    }

    fn ptr_eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.route_config, &other.route_config)
            && ListenerMetadata::arc_eq(&self.listener_metadata, &other.listener_metadata)
            && self.virtual_host_index == other.virtual_host_index
            && self.clusters.len() == other.clusters.len()
            && self
                .clusters
                .iter()
                .all(|(name, res)| match (res, other.clusters.get(name)) {
                    (Ok(a), Some(Ok(b))) => a.ptr_eq(b),
                    (Err(a), Some(Err(b))) => a == b,
                    _ => false,
                })
    }
}

/// The latest xDS configuration, or why it failed to resolve.
pub type XdsConfigResult = Result<Arc<XdsConfig>, XdsConfigError>;

/// Per-cluster resource watches supplied by [`XdsRouter`](crate::xds::routing::XdsRouter)
/// when provisioning a cluster's load-balanced channel.
pub(crate) struct ClusterWatches {
    pub(crate) cluster: CacheWatch<Arc<ClusterResource>>,
    pub(crate) endpoints: CacheWatch<Arc<EndpointsResource>>,
}

impl ClusterWatches {
    /// Creates connected CDS and EDS sender/receiver pairs for tests.
    #[cfg(test)]
    pub(crate) fn channel(
        cluster: Option<Arc<ClusterResource>>,
        endpoints: Option<Arc<EndpointsResource>>,
    ) -> (
        CacheSender<ClusterResource>,
        CacheSender<EndpointsResource>,
        Self,
    ) {
        let (cluster_tx, cluster) = CacheWatch::channel(cluster);
        let (endpoints_tx, endpoints) = CacheWatch::channel(endpoints);
        (cluster_tx, endpoints_tx, Self { cluster, endpoints })
    }

    /// Already-closed watches for mock/test callers without live xDS feeds.
    #[cfg(test)]
    pub(crate) fn closed() -> Self {
        Self::channel(None, None).2
    }
}

/// Sending half of a single-resource watch channel paired with [`CacheWatch`].
///
/// Dropping the sender closes all associated [`CacheWatch`] receivers.
pub(crate) struct CacheSender<T> {
    tx: watch::Sender<Option<Arc<T>>>,
}

impl<T> CacheSender<T> {
    /// Publishes `value` unless the channel already holds the same [`Arc`].
    pub(crate) fn send(&self, value: Arc<T>) {
        self.tx.send_if_modified(|slot| {
            if slot.as_ref().is_some_and(|prev| Arc::ptr_eq(prev, &value)) {
                false
            } else {
                *slot = Some(value);
                true
            }
        });
    }
}

/// Watches a value for updates.
///
/// Each [`next`](Self::next) call waits for a value newer than the last one it
/// returned; the first call returns the current value, if there is one.
/// Intermediate updates may be skipped.
#[derive(Debug)]
pub struct CacheWatch<T> {
    rx: watch::Receiver<Option<T>>,
}

impl<T: Clone> CacheWatch<T> {
    fn from_receiver(mut rx: watch::Receiver<Option<T>>) -> Self {
        if rx.borrow().is_some() {
            // Ensure late watchers see the existing value on first next().
            rx.mark_changed();
        }
        Self { rx }
    }

    /// Returns the latest published value without waiting or marking it seen by [`next`](Self::next).
    #[must_use]
    pub fn current(&self) -> Option<T> {
        self.rx.borrow().clone()
    }

    /// Waits for the next update and returns it, or `None` once no more
    /// updates can arrive.
    pub async fn next(&mut self) -> Option<T> {
        loop {
            if self.rx.changed().await.is_err() {
                return None;
            }
            let val = self.rx.borrow_and_update().clone();
            if val.is_some() {
                return val;
            }
        }
    }
}

impl<T> CacheWatch<Arc<T>> {
    /// Creates a connected sender/receiver pair with an optional initial value.
    ///
    /// When `initial` is `Some`, the returned [`CacheWatch`] yields it on the
    /// first [`next`](Self::next) call even if no further updates are sent.
    pub(crate) fn channel(initial: Option<Arc<T>>) -> (CacheSender<T>, Self) {
        let (tx, rx) = watch::channel(initial);
        (CacheSender { tx }, Self::from_receiver(rx))
    }
}

/// Latest validated [`XdsConfig`] snapshot channel published by the resource
/// manager and watched by [`XdsRouter`](crate::xds::routing::XdsRouter).
pub(crate) struct XdsCache {
    config_tx: watch::Sender<Option<XdsConfigResult>>,
}

impl XdsCache {
    /// Creates a new empty cache with no published snapshot.
    pub(crate) fn new() -> Self {
        let (config_tx, _) = watch::channel(None);
        Self { config_tx }
    }

    /// Publishes a new atomic [`XdsConfig`] snapshot unless an identical
    /// pointer-equal snapshot is already active.
    pub(crate) fn publish(&self, config: Arc<XdsConfig>) {
        self.config_tx.send_if_modified(|slot| {
            if matches!(slot, Some(Ok(prev)) if prev.ptr_eq(&config)) {
                false
            } else {
                *slot = Some(Ok(config));
                true
            }
        });
    }

    /// Publishes a top-level [`XdsConfigError`] unless the same error is
    /// already active.
    pub(crate) fn publish_error(&self, err: XdsConfigError) {
        self.config_tx.send_if_modified(|slot| {
            if matches!(slot, Some(Err(prev)) if prev == &err) {
                false
            } else {
                *slot = Some(Err(err));
                true
            }
        });
    }

    /// Watches [`XdsConfigResult`] updates.
    pub(crate) fn watch(&self) -> CacheWatch<XdsConfigResult> {
        CacheWatch::from_receiver(self.config_tx.subscribe())
    }

    /// Returns the currently published [`XdsConfig`], if `Ok`.
    #[cfg(test)]
    pub(crate) fn current(&self) -> Option<Arc<XdsConfig>> {
        match self.config_tx.borrow().as_ref()? {
            Ok(cfg) => Some(Arc::clone(cfg)),
            Err(_) => None,
        }
    }

    /// Returns the currently published [`XdsConfigResult`], if any.
    #[cfg(test)]
    pub(crate) fn current_result(&self) -> Option<XdsConfigResult> {
        self.config_tx.borrow().clone()
    }

    /// Publishes `route_config` immediately for pure route-matching / mock
    /// tests, pinning virtual host `0` and populating stub CDS + empty EDS
    /// resources for every referenced cluster.
    #[cfg(test)]
    pub(crate) fn publish_route_config_for_test(&self, route_config: Arc<RouteConfigResource>) {
        use crate::xds::resource::circuit_breaking::CircuitBreakingConfig;
        use crate::xds::resource::cluster::LbPolicy;

        let clusters = route_config.virtual_hosts[0]
            .cluster_names()
            .into_iter()
            .map(|name| {
                (
                    name.to_string(),
                    Ok(ClusterSnapshot {
                        cluster: Arc::new(ClusterResource {
                            name: name.to_string(),
                            eds_service_name: None,
                            lb_policy: LbPolicy::RoundRobin,
                            security: None,
                            circuit_breaking: CircuitBreakingConfig::default(),
                            outlier_detection: Default::default(),
                        }),
                        endpoints: Some(Arc::new(EndpointsResource {
                            cluster_name: name.to_string(),
                            localities: vec![],
                        })),
                        resolution_note: None,
                    }),
                )
            })
            .collect();
        self.publish(Arc::new(XdsConfig {
            route_config,
            listener_metadata: ListenerMetadata::empty_arc(),
            virtual_host_index: 0,
            clusters,
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::xds::resource::cluster::LbPolicy;

    fn make_route_config(name: &str) -> Arc<RouteConfigResource> {
        use crate::xds::resource::route_config::{
            PathSpecifierConfig, RouteConfig, RouteConfigAction, RouteConfigMatch,
            VirtualHostConfig,
        };
        Arc::new(RouteConfigResource {
            name: name.to_string(),
            virtual_hosts: vec![VirtualHostConfig {
                name: "vh1".to_string(),
                domains: vec!["*".to_string()],
                routes: vec![RouteConfig {
                    hash_policies: vec![],
                    match_criteria: RouteConfigMatch {
                        path_specifier: PathSpecifierConfig::Prefix("/".to_string()),
                        headers: vec![],
                        case_sensitive: true,
                        match_fraction: None,
                    },
                    action: RouteConfigAction::Cluster("cluster-1".to_string()),
                    retry_config: None,
                    max_stream_duration: None,
                }],
            }],
            metadata: Default::default(),
        })
    }

    fn make_cluster(name: &str, lb: LbPolicy) -> Arc<ClusterResource> {
        use crate::xds::resource::circuit_breaking::CircuitBreakingConfig;

        Arc::new(ClusterResource {
            name: name.to_string(),
            eds_service_name: None,
            lb_policy: lb,
            security: None,
            circuit_breaking: CircuitBreakingConfig::default(),
            outlier_detection: Default::default(),
        })
    }

    fn make_endpoints(cluster_name: &str) -> Arc<EndpointsResource> {
        use crate::client::endpoint::EndpointAddress;
        use crate::xds::resource::endpoints::{HealthStatus, LocalityEndpoints, ResolvedEndpoint};
        Arc::new(EndpointsResource {
            cluster_name: cluster_name.to_string(),
            localities: vec![LocalityEndpoints {
                locality: None,
                endpoints: vec![ResolvedEndpoint {
                    endpoint: Arc::new(EndpointAddress::new("10.0.0.1", 8080).into()),
                    health_status: HealthStatus::Healthy,
                    load_balancing_weight: 1,
                }],
                load_balancing_weight: 100,
                priority: 0,
            }],
        })
    }

    #[tokio::test]
    async fn late_watcher_sees_existing_snapshot_and_error() {
        let cache = XdsCache::new();
        cache.publish_route_config_for_test(make_route_config("rc-1"));

        let snapshot = cache.watch().next().await.unwrap().unwrap();
        assert_eq!(snapshot.route_config.name, "rc-1");
        assert!(snapshot.clusters["cluster-1"].is_ok());

        cache.publish_error(XdsConfigError("lds missing".into()));
        assert_eq!(
            cache.watch().next().await.unwrap().unwrap_err(),
            XdsConfigError("lds missing".into())
        );
    }

    #[tokio::test]
    async fn channel_delivers_initial_and_subsequent_updates() {
        let initial = make_cluster("c1", LbPolicy::RoundRobin);
        let (tx, mut watch) = CacheWatch::channel(Some(Arc::clone(&initial)));

        let first = watch.next().await.unwrap();
        assert!(Arc::ptr_eq(&first, &initial));

        let updated = make_cluster("c1", LbPolicy::LeastRequest(Default::default()));
        tx.send(Arc::clone(&updated));
        let second = watch.next().await.unwrap();
        assert!(Arc::ptr_eq(&second, &updated));
    }

    #[tokio::test]
    async fn channel_dedupes_identical_arc_without_waking_receiver() {
        let c1 = make_cluster("c1", LbPolicy::RoundRobin);
        let (tx, mut watch) = CacheWatch::channel(Some(Arc::clone(&c1)));
        let _ = watch.next().await.unwrap();

        // Re-sending the exact same Arc must not wake the watcher.
        tx.send(Arc::clone(&c1));
        let woken = tokio::time::timeout(std::time::Duration::from_millis(20), watch.next()).await;
        assert!(woken.is_err(), "unchanged Arc should not notify watcher");

        // Sending a distinct Arc wakes the watcher immediately.
        let c2 = make_cluster("c1", LbPolicy::LeastRequest(Default::default()));
        tx.send(Arc::clone(&c2));
        let next = watch.next().await.unwrap();
        assert!(Arc::ptr_eq(&next, &c2));
    }

    #[tokio::test]
    async fn channel_closes_when_sender_dropped() {
        let initial = make_cluster("c1", LbPolicy::RoundRobin);
        let (tx, mut watch) = CacheWatch::channel(Some(Arc::clone(&initial)));
        drop(tx);

        // Unseen initial value is still delivered before reporting closure.
        let seen = watch.next().await.unwrap();
        assert!(Arc::ptr_eq(&seen, &initial));
        assert!(watch.next().await.is_none());

        let mut closed = ClusterWatches::closed();
        assert!(closed.cluster.next().await.is_none());
        assert!(closed.endpoints.next().await.is_none());
    }

    #[tokio::test]
    async fn config_publish_dedupes_and_handles_errors() {
        let cache = XdsCache::new();
        let mut watch = cache.watch();

        let rc = make_route_config("rc-1");
        let c1 = make_cluster("cluster-1", LbPolicy::RoundRobin);
        let ep1 = make_endpoints("cluster-1");
        let cfg = Arc::new(XdsConfig {
            route_config: Arc::clone(&rc),
            listener_metadata: ListenerMetadata::empty_arc(),
            virtual_host_index: 0,
            clusters: HashMap::from([(
                "cluster-1".to_string(),
                Ok(ClusterSnapshot {
                    cluster: Arc::clone(&c1),
                    endpoints: Some(Arc::clone(&ep1)),
                    resolution_note: None,
                }),
            )]),
        });

        cache.publish(Arc::clone(&cfg));
        let received = watch.next().await.unwrap().unwrap();
        assert!(Arc::ptr_eq(&received, &cfg));

        // Identical pointer-equal snapshot must not wake watcher.
        let duplicate_cfg = Arc::new(XdsConfig {
            route_config: rc,
            listener_metadata: ListenerMetadata::empty_arc(),
            virtual_host_index: 0,
            clusters: HashMap::from([(
                "cluster-1".to_string(),
                Ok(ClusterSnapshot {
                    cluster: c1,
                    endpoints: Some(ep1),
                    resolution_note: None,
                }),
            )]),
        });
        cache.publish(duplicate_cfg);
        let dup = tokio::time::timeout(std::time::Duration::from_millis(20), watch.next()).await;
        assert!(dup.is_err(), "pointer-equal snapshot must not notify");

        // Top-level errors wake existing watchers and dedupe consecutive repeats.
        cache.publish_error(XdsConfigError("lds missing".into()));
        assert_eq!(
            watch.next().await.unwrap().unwrap_err(),
            XdsConfigError("lds missing".into())
        );
        cache.publish_error(XdsConfigError("lds missing".into()));
        let dup_err =
            tokio::time::timeout(std::time::Duration::from_millis(20), watch.next()).await;
        assert!(dup_err.is_err(), "duplicate error must not notify");
    }

    #[test]
    fn config_view_lists_clusters_and_connectable_endpoints() {
        use crate::client::endpoint::EndpointAddress;
        use crate::xds::resource::endpoints::{HealthStatus, LocalityEndpoints, ResolvedEndpoint};

        let endpoint =
            |host: &str, hostname: &str, health_status, load_balancing_weight| ResolvedEndpoint {
                endpoint: Arc::new(
                    XdsEndpoint::new(EndpointAddress::new(host, 8080))
                        .with_hostname(hostname.to_string()),
                ),
                health_status,
                load_balancing_weight,
            };
        let endpoints = Arc::new(EndpointsResource {
            cluster_name: "ok".to_string(),
            localities: vec![LocalityEndpoints {
                locality: None,
                endpoints: vec![
                    endpoint("10.0.0.1", "node-1.example.com", HealthStatus::Healthy, 7),
                    endpoint("10.0.0.2", "", HealthStatus::Unhealthy, 5),
                    endpoint("10.0.0.3", "", HealthStatus::Unknown, 3),
                    endpoint("10.0.0.1", "dup.example.com", HealthStatus::Healthy, 99),
                ],
                load_balancing_weight: 100,
                priority: 0,
            }],
        });
        let snapshot = |name, endpoints, resolution_note: Option<&str>| {
            Ok(ClusterSnapshot {
                cluster: make_cluster(name, LbPolicy::RoundRobin),
                endpoints,
                resolution_note: resolution_note.map(Into::into),
            })
        };
        let config = XdsConfig {
            route_config: make_route_config("rc-1"),
            listener_metadata: ListenerMetadata::empty_arc(),
            virtual_host_index: 0,
            clusters: HashMap::from([
                ("ok".to_string(), snapshot("ok", Some(endpoints), None)),
                (
                    "no-eds".to_string(),
                    snapshot("no-eds", None, Some("eds failed")),
                ),
                ("no-cds".to_string(), Err(ClusterError("cds failed".into()))),
            ]),
        };

        let clusters: HashMap<_, _> = config.clusters().collect();
        assert_eq!(clusters.len(), 3);

        let ok = clusters["ok"].unwrap();
        let addresses: Vec<_> = ok.endpoints().unwrap().map(|ep| ep.address()).collect();
        assert_eq!(
            addresses,
            [
                &EndpointAddress::new("10.0.0.1", 8080),
                &EndpointAddress::new("10.0.0.3", 8080),
            ]
        );
        let weighted: Vec<_> = ok.weighted_endpoints().unwrap().collect();
        assert_eq!(
            weighted,
            [
                WeightedEndpoint::new(
                    XdsEndpoint::new(EndpointAddress::new("10.0.0.1", 8080))
                        .with_hostname("node-1.example.com".to_string()),
                    7,
                ),
                WeightedEndpoint::new(XdsEndpoint::new(EndpointAddress::new("10.0.0.3", 8080)), 3),
            ]
        );
        assert_eq!(ok.resolution_note(), None);

        let no_eds = clusters["no-eds"].unwrap();
        assert!(no_eds.endpoints().is_none());
        assert!(no_eds.weighted_endpoints().is_none());
        assert_eq!(no_eds.resolution_note(), Some("eds failed"));

        assert_eq!(clusters["no-cds"].unwrap_err().to_string(), "cds failed");
    }

    #[tokio::test]
    async fn config_publish_wakes_on_listener_metadata_change() {
        use bytes::Bytes;

        let cache = XdsCache::new();
        let mut watch = cache.watch();
        let rc = make_route_config("rc-1");
        let cfg = |listener_metadata: Arc<ListenerMetadata>| {
            Arc::new(XdsConfig {
                route_config: Arc::clone(&rc),
                listener_metadata,
                virtual_host_index: 0,
                clusters: HashMap::new(),
            })
        };

        cache.publish(cfg(ListenerMetadata::empty_arc()));
        assert!(
            watch
                .next()
                .await
                .unwrap()
                .unwrap()
                .listener_metadata()
                .is_empty()
        );

        // Distinct empty Arc is deduplicated against empty_arc().
        cache.publish(cfg(Arc::new(ListenerMetadata::default())));
        assert!(
            tokio::time::timeout(std::time::Duration::from_millis(20), watch.next())
                .await
                .is_err()
        );

        let meta = Arc::new(ListenerMetadata::from_encoded(
            HashMap::from([("ext".to_string(), Bytes::from_static(b"v1"))]),
            HashMap::new(),
        ));
        cache.publish(cfg(Arc::clone(&meta)));
        assert_eq!(
            watch
                .next()
                .await
                .unwrap()
                .unwrap()
                .listener_metadata()
                .filter_metadata("ext")
                .as_deref(),
            Some(&b"v1"[..])
        );

        // Same Arc does not re-notify; clearing back to empty does.
        cache.publish(cfg(meta));
        assert!(
            tokio::time::timeout(std::time::Duration::from_millis(20), watch.next())
                .await
                .is_err()
        );
        cache.publish(cfg(ListenerMetadata::empty_arc()));
        assert!(
            watch
                .next()
                .await
                .unwrap()
                .unwrap()
                .listener_metadata()
                .is_empty()
        );
    }

    #[tokio::test]
    async fn cache_watch_current_reads_latest_without_consuming_next() {
        let (tx, mut watch) = CacheWatch::channel(None);
        assert!(watch.current().is_none());

        let c1 = make_cluster("c1", LbPolicy::RoundRobin);
        tx.send(Arc::clone(&c1));
        assert!(Arc::ptr_eq(&watch.current().unwrap(), &c1));
        assert!(Arc::ptr_eq(&watch.next().await.unwrap(), &c1));
        assert!(Arc::ptr_eq(&watch.current().unwrap(), &c1));

        let c2 = make_cluster("c2", LbPolicy::LeastRequest(Default::default()));
        tx.send(Arc::clone(&c2));
        assert!(Arc::ptr_eq(&watch.current().unwrap(), &c2));
        assert!(Arc::ptr_eq(&watch.next().await.unwrap(), &c2));

        drop(tx);
        assert!(Arc::ptr_eq(&watch.current().unwrap(), &c2));
        assert!(watch.next().await.is_none());
    }

    #[test]
    fn xds_config_route_metadata_and_resolve_route() {
        use bytes::Bytes;

        use crate::xds::resource::route_config::{
            HeaderMatchSpecifierConfig, HeaderMatcherConfig, PathSpecifierConfig, RouteConfig,
            RouteConfigMatch, VirtualHostConfig,
        };
        use crate::xds::resource::string_matcher::StringMatcher;

        let route = |path_specifier, headers, match_fraction, action| RouteConfig {
            hash_policies: vec![],
            match_criteria: RouteConfigMatch {
                path_specifier,
                headers,
                case_sensitive: true,
                match_fraction,
            },
            action,
            retry_config: None,
            max_stream_duration: None,
        };
        let hdr = |name: &str, matcher| HeaderMatcherConfig {
            name: name.to_string(),
            match_specifier: HeaderMatchSpecifierConfig::String(matcher),
            invert_match: false,
        };

        let route_config = Arc::new(RouteConfigResource {
            name: "rc-multi".to_string(),
            virtual_hosts: vec![
                VirtualHostConfig {
                    name: "vh-other".to_string(),
                    domains: vec!["other.example".to_string()],
                    routes: vec![route(
                        PathSpecifierConfig::Prefix("/".to_string()),
                        vec![],
                        None,
                        RouteConfigAction::Cluster("wrong-vh-cluster".to_string()),
                    )],
                },
                VirtualHostConfig {
                    name: "vh-selected".to_string(),
                    domains: vec!["*".to_string()],
                    routes: vec![
                        route(
                            PathSpecifierConfig::Prefix("/svc/".to_string()),
                            vec![],
                            Some(0),
                            RouteConfigAction::Cluster("never-matched".to_string()),
                        ),
                        route(
                            PathSpecifierConfig::Prefix("/svc/".to_string()),
                            vec![],
                            Some(500_000),
                            RouteConfigAction::Cluster("partial-fraction".to_string()),
                        ),
                        route(
                            PathSpecifierConfig::Prefix("/svc/".to_string()),
                            vec![
                                hdr(
                                    "x-shard",
                                    StringMatcher::Exact {
                                        value: "p2".to_string(),
                                        ignore_case: false,
                                    },
                                ),
                                hdr(
                                    "content-type",
                                    StringMatcher::Prefix {
                                        value: "application/grpc".to_string(),
                                        ignore_case: false,
                                    },
                                ),
                            ],
                            Some(1_000_000),
                            RouteConfigAction::Cluster("cluster-p2".to_string()),
                        ),
                        route(
                            PathSpecifierConfig::Path("/svc/Weighted".to_string()),
                            vec![],
                            None,
                            RouteConfigAction::WeightedClusters(vec![
                                WeightedCluster {
                                    name: "cluster-w1".to_string(),
                                    weight: 30,
                                },
                                WeightedCluster {
                                    name: "cluster-w2".to_string(),
                                    weight: 70,
                                },
                            ]),
                        ),
                        route(
                            PathSpecifierConfig::Prefix("/svc/".to_string()),
                            vec![],
                            None,
                            RouteConfigAction::Cluster("cluster-default".to_string()),
                        ),
                    ],
                },
            ],
            metadata: RouteConfigMetadata::from_encoded(
                HashMap::from([("route.ns".to_string(), Bytes::from_static(b"meta-v1"))]),
                HashMap::new(),
            ),
        });

        let cfg = XdsConfig {
            route_config: Arc::clone(&route_config),
            listener_metadata: ListenerMetadata::empty_arc(),
            virtual_host_index: 1,
            clusters: HashMap::new(),
        };
        assert_eq!(
            cfg.route_metadata().filter_metadata("route.ns").as_deref(),
            Some(&b"meta-v1"[..])
        );

        let empty = http::HeaderMap::new();
        assert_eq!(
            cfg.resolve_route("/svc/Foo", &empty),
            Some(RouteTarget::Cluster("cluster-default"))
        );
        assert_eq!(
            cfg.resolve_route("/svc/Foo", &empty)
                .and_then(|t| t.as_cluster()),
            Some("cluster-default")
        );
        assert_eq!(cfg.resolve_route("/other/Foo", &empty), None);

        let mut shard = http::HeaderMap::new();
        shard.insert("x-shard", "p2".parse().unwrap());
        assert_eq!(
            cfg.resolve_route("/svc/Foo", &shard),
            Some(RouteTarget::Cluster("cluster-p2"))
        );

        let weighted = cfg.resolve_route("/svc/Weighted", &empty).unwrap();
        assert_eq!(weighted.as_cluster(), None);
        assert_eq!(
            weighted,
            cfg.resolve_route("/svc/Weighted", &empty).unwrap()
        );
        match weighted {
            RouteTarget::WeightedClusters(clusters) => {
                let pairs: Vec<_> = clusters.iter().map(|c| (c.name(), c.weight())).collect();
                assert_eq!(pairs, vec![("cluster-w1", 30), ("cluster-w2", 70)]);
            }
            other => panic!("expected WeightedClusters, got {other:?}"),
        }

        let oob = XdsConfig {
            route_config,
            listener_metadata: ListenerMetadata::empty_arc(),
            virtual_host_index: 99,
            clusters: HashMap::new(),
        };
        assert_eq!(oob.resolve_route("/svc/Foo", &empty), None);
    }
}
