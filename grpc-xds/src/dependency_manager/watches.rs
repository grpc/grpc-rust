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

//! The watches below the route configuration (CDS, EDS and DNS), and their
//! cached states.

use std::collections::HashMap;
use std::collections::HashSet;
use std::ops::ControlFlow;
use std::task::Context;
use std::task::Poll;

use xds_client::ProcessingDone;
use xds_client::Resource;
use xds_client::ResourceEvent;
use xds_client::ResourceWatcher;

use super::cluster_graph::CachedResources;
use super::cluster_graph::DnsTarget;
use super::cluster_graph::RequiredWatches;
use super::dns::DnsWatches;
use super::state::WatchState;
use crate::client_pool::SharedXdsClient;
use crate::resource::ClusterResource;
use crate::resource::EndpointAddress;
use crate::resource::EndpointsResource;

/// The CDS, EDS and DNS watches, and the cached state of each.
///
/// Only [`Self::reconcile`] adds or removes watches. The cluster graph walk
/// reads the cached states through [`CachedResources`].
pub(super) struct Watches {
    /// The CDS watches, by cluster name.
    clusters: HashMap<String, Watch<ClusterResource>>,
    /// The EDS watches, by EDS service name.
    endpoints: HashMap<String, Watch<EndpointsResource>>,
    /// The LogicalDNS watches, by target.
    dns: DnsWatches,
}

/// An xDS resource watch, and the cached state of its resource.
#[derive(Debug)]
struct Watch<T: Resource> {
    watcher: ResourceWatcher<T>,
    state: WatchState<T>,
}

/// An xDS resource event for one of the [`Watches`].
#[derive(Debug)]
pub(super) enum ClusterGraphEvent {
    Cluster(String, ResourceEvent<ClusterResource>),
    Endpoints(String, ResourceEvent<EndpointsResource>),
}

impl CachedResources for Watches {
    fn cluster(&self, name: &str) -> Option<&WatchState<ClusterResource>> {
        self.clusters.get(name).map(|watch| &watch.state)
    }

    fn endpoints(&self, eds_service_name: &str) -> Option<&WatchState<EndpointsResource>> {
        self.endpoints
            .get(eds_service_name)
            .map(|watch| &watch.state)
    }

    fn dns(&self, target: &DnsTarget) -> Option<&WatchState<[EndpointAddress]>> {
        self.dns.get(target)
    }
}

impl Watches {
    pub(super) fn new(dns: DnsWatches) -> Self {
        Self {
            clusters: HashMap::new(),
            endpoints: HashMap::new(),
            dns,
        }
    }

    /// Starts the watches in `required` that don't exist yet, and drops the
    /// ones that aren't in it. Dropping a watcher unsubscribes from its
    /// resource and discards any unpolled events for it.
    ///
    /// A new watch starts as [`WatchState::Pending`].
    pub(super) fn reconcile(&mut self, client: &SharedXdsClient, required: &RequiredWatches) {
        reconcile(client, &mut self.clusters, &required.clusters);
        reconcile(client, &mut self.endpoints, &required.eds_services);
        self.dns.reconcile(&required.dns_targets);
    }

    /// Triggers re-resolution on every active LogicalDNS watch (gRFC A74).
    pub(super) fn resolve_all_dns(&mut self) {
        self.dns.resolve_all();
    }

    /// Applies one pass of DNS work and reports whether it yielded any updates.
    pub(super) fn poll_dns_updates(&mut self, cx: &mut Context<'_>) -> bool {
        self.dns.poll_updates(cx)
    }

    /// Scans the CDS and EDS watches, breaking if the `XdsClient` has stopped.
    pub(super) fn poll_xds_events(
        &mut self,
        cx: &mut Context<'_>,
        mut on_event: impl FnMut(ClusterGraphEvent),
    ) -> ControlFlow<()> {
        poll_xds_watches(
            &mut self.clusters,
            cx,
            ClusterGraphEvent::Cluster,
            &mut on_event,
        )?;
        poll_xds_watches(
            &mut self.endpoints,
            cx,
            ClusterGraphEvent::Endpoints,
            &mut on_event,
        )
    }

    /// Applies `event` to its cached state and returns its flow-control token.
    pub(super) fn apply(&mut self, event: ClusterGraphEvent) -> ProcessingDone {
        const WATCHED: &str = "reconcile drops the events of the watches that it drops";
        match event {
            ClusterGraphEvent::Cluster(name, event) => {
                let watch = self.clusters.get_mut(&name).expect(WATCHED);
                watch
                    .state
                    .apply(event, |e| format!("CDS resource {name}: {e}").into())
            }
            ClusterGraphEvent::Endpoints(name, event) => {
                let watch = self.endpoints.get_mut(&name).expect(WATCHED);
                watch
                    .state
                    .apply(event, |e| format!("EDS resource {name}: {e}").into())
            }
        }
    }
}

/// Makes `watches` hold exactly the names in `required`.
fn reconcile<T: Resource>(
    client: &SharedXdsClient,
    watches: &mut HashMap<String, Watch<T>>,
    required: &HashSet<String>,
) {
    watches.retain(|name, _| required.contains(name));
    for name in required {
        if !watches.contains_key(name) {
            let watch = Watch {
                watcher: client.watch(name.clone()),
                state: WatchState::Pending,
            };
            watches.insert(name.clone(), watch);
        }
    }
}

/// Forwards every ready event on `watches` to `on_event`, breaking as soon as
/// any watcher closes.
fn poll_xds_watches<T: Resource>(
    watches: &mut HashMap<String, Watch<T>>,
    cx: &mut Context<'_>,
    make_event: fn(String, ResourceEvent<T>) -> ClusterGraphEvent,
    on_event: &mut impl FnMut(ClusterGraphEvent),
) -> ControlFlow<()> {
    for (name, watch) in watches {
        while let Poll::Ready(event) = watch.watcher.poll_next(cx) {
            let Some(event) = event else {
                return ControlFlow::Break(());
            };
            on_event(make_event(name.clone(), event));
        }
    }
    ControlFlow::Continue(())
}

#[cfg(test)]
impl Watches {
    /// The names of the CDS watches.
    pub(super) fn cluster_names(&self) -> impl Iterator<Item = &String> {
        self.clusters.keys()
    }

    /// The names of the EDS watches.
    pub(super) fn endpoint_names(&self) -> impl Iterator<Item = &String> {
        self.endpoints.keys()
    }

    /// The targets of the LogicalDNS watches.
    pub(super) fn dns_targets(&self) -> impl Iterator<Item = &DnsTarget> {
        self.dns.targets()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::task::Waker;

    use grpc::rt::test_runtime;

    use super::super::dns::test_dns::FakeDns;
    use super::*;

    fn names<V>(map: &HashMap<String, V>) -> Vec<&str> {
        let mut names: Vec<&str> = map.keys().map(String::as_str).collect();
        names.sort_unstable();
        names
    }

    fn required_clusters(names: &[&str]) -> RequiredWatches {
        RequiredWatches {
            clusters: names.iter().map(|name| (*name).to_owned()).collect(),
            ..Default::default()
        }
    }

    fn test_watches(dns: Option<Arc<FakeDns>>) -> Watches {
        Watches::new(DnsWatches::with_fake(
            test_runtime(),
            "example.com:443".to_owned(),
            dns,
        ))
    }

    #[test]
    fn reconcile_adds_and_drops_watches() {
        let client = SharedXdsClient::disconnected();
        let mut watches = test_watches(Some(FakeDns::new()));
        watches.reconcile(&client, &required_clusters(&["a", "b"]));
        watches.clusters.get_mut("a").unwrap().state = WatchState::Failed("kept".into());

        watches.reconcile(&client, &required_clusters(&["a", "c"]));

        assert_eq!(names(&watches.clusters), ["a", "c"]);
        // An existing watch keeps its state; a new one starts pending.
        assert!(
            matches!(watches.cluster("a"), Some(WatchState::Failed(reason)) if &**reason == "kept")
        );
        assert!(matches!(watches.cluster("c"), Some(WatchState::Pending)));
        assert!(watches.cluster("b").is_none());
    }

    #[test]
    fn reconcile_discards_pending_dns_work_for_dropped_watches() {
        let client = SharedXdsClient::disconnected();
        let dns = FakeDns::new();
        let two_targets = RequiredWatches {
            dns_targets: ["a.example.com", "b.example.com"]
                .map(|host| DnsTarget {
                    host: host.to_owned(),
                    port: 443,
                })
                .into(),
            ..Default::default()
        };
        let none = RequiredWatches::default();
        let mut watches = test_watches(Some(Arc::clone(&dns)));
        let mut cx = Context::from_waker(Waker::noop());

        // Results scheduled synchronously on build are discarded if the watches
        // are dropped before polling.
        dns.schedule_on_build(
            "a.example.com:443",
            FakeDns::update_with_addrs(&["10.0.0.1:443"], None),
        );
        dns.schedule_on_build(
            "b.example.com:443",
            FakeDns::update_with_addrs(&["10.0.0.2:443"], None),
        );
        watches.reconcile(&client, &two_targets);
        watches.reconcile(&client, &none);
        assert!(!watches.poll_dns_updates(&mut cx));

        // Dropping a FailedToStart watch before polling also drops its pending
        // construction error.
        let mut watches = test_watches(None);
        watches.reconcile(&client, &two_targets);
        watches.reconcile(&client, &none);
        assert!(!watches.poll_dns_updates(&mut cx));
    }

    #[test]
    fn closed_watcher_ends_updates() {
        // A disconnected client's watchers are closed from the start.
        let mut watches = test_watches(Some(FakeDns::new()));
        watches.reconcile(&SharedXdsClient::disconnected(), &required_clusters(&["a"]));
        let mut cx = Context::from_waker(Waker::noop());
        let mut events = Vec::new();
        assert!(
            watches
                .poll_xds_events(&mut cx, |e| events.push(e))
                .is_break()
        );
        assert!(events.is_empty());
    }
}
