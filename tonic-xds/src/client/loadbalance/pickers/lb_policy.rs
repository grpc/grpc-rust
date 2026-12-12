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

//! Channel picker that follows the cluster's CDS load-balancing policy.

use std::sync::{Arc, Mutex};

use arc_swap::ArcSwapOption;
use http::Request;
use indexmap::IndexMap;
use tokio::sync::watch;
use tower::load::Load;

use crate::client::endpoint::{EndpointAddress, WeightedEndpoint};
use crate::client::loadbalance::pickers::ChannelPicker;
use crate::client::loadbalance::pickers::least_request::LeastRequestPicker;
use crate::client::loadbalance::pickers::p2c::P2cPicker;
use crate::client::loadbalance::pickers::ring_hash::{RingHashConfig, RingHashPicker};
use crate::xds::resource::cluster::LbPolicy;

/// Dispatches each pick to the picker for the cluster's current [`LbPolicy`].
///
/// The policy is read on every pick, so a CDS update takes effect on the next
/// request without rebuilding the balancer.
pub(crate) struct LbPolicyPicker {
    policy: watch::Receiver<LbPolicy>,
    // Serialize seeding a new ring with EDS rebuilds, never with steady-state picks.
    members: Mutex<IndexMap<EndpointAddress, WeightedEndpoint>>,
    ring: ArcSwapOption<RingHashPicker>,
}

impl LbPolicyPicker {
    pub(crate) fn new(policy: watch::Receiver<LbPolicy>) -> Self {
        Self {
            policy,
            members: Mutex::default(),
            ring: ArcSwapOption::empty(),
        }
    }

    fn seed_ring(&self, config: RingHashConfig) -> Arc<RingHashPicker> {
        let members = self.members.lock().unwrap();
        let picker = Arc::new(RingHashPicker::new(config));
        picker.rebuild(&members);
        self.ring.store(Some(picker.clone()));
        picker
    }
}

impl<S, B> ChannelPicker<S, Request<B>> for LbPolicyPicker
where
    S: Load,
    S::Metric: PartialOrd,
{
    fn pick<'a>(&self, req: &Request<B>, ready: &'a IndexMap<EndpointAddress, S>) -> Option<&'a S> {
        let policy = *self.policy.borrow();
        if !matches!(policy, LbPolicy::RingHash(_)) && self.ring.load().is_some() {
            self.ring.store(None);
        }
        match policy {
            LbPolicy::RoundRobin => P2cPicker.pick(req, ready),
            LbPolicy::LeastRequest(settings) => LeastRequestPicker::new(settings).pick(req, ready),
            LbPolicy::RingHash(settings) => {
                let config = RingHashConfig {
                    min_ring_size: settings.min_ring_size(),
                    max_ring_size: settings.max_ring_size(),
                };
                if let Some(ring) = self.ring.load().as_ref().filter(|r| r.config == config) {
                    return ring.pick(req, ready);
                }
                self.seed_ring(config).pick(req, ready)
            }
        }
    }

    fn on_members_changed(&self, members: &IndexMap<EndpointAddress, WeightedEndpoint>) {
        let mut latest = self.members.lock().unwrap();
        // The built-in ring is uniform and keyed by primary address only.
        if latest.keys().eq(members.keys()) {
            return;
        }
        latest.clone_from(members);
        if let Some(ring) = self.ring.load().as_ref() {
            ring.rebuild(members);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    /// A minimal Load impl for testing. Stores a fixed load value.
    struct MockChannel {
        load: AtomicU64,
    }

    impl Load for MockChannel {
        type Metric = u64;
        fn load(&self) -> Self::Metric {
            self.load.load(Ordering::Relaxed)
        }
    }

    /// Two endpoints: one with load 100 and one idle.
    fn busy_and_idle() -> IndexMap<EndpointAddress, MockChannel> {
        let channel = |load| MockChannel {
            load: AtomicU64::new(load),
        };
        let mut ready = IndexMap::new();
        ready.insert(EndpointAddress::new("127.0.0.1", 8080), channel(100));
        ready.insert(EndpointAddress::new("127.0.0.1", 8081), channel(0));
        ready
    }

    fn busy_pick_count(
        picker: &LbPolicyPicker,
        ready: &IndexMap<EndpointAddress, MockChannel>,
    ) -> usize {
        let req = Request::new(());
        (0..1_000)
            .filter(|_| picker.pick(&req, ready).unwrap().load() == 100)
            .count()
    }

    fn least_request() -> LbPolicy {
        LbPolicy::LeastRequest(Default::default())
    }

    #[test]
    fn test_round_robin_uses_p2c() {
        let (_tx, rx) = watch::channel(LbPolicy::RoundRobin);

        // P2C always compares both of two endpoints, so the idle one always wins.
        assert_eq!(
            busy_pick_count(&LbPolicyPicker::new(rx), &busy_and_idle()),
            0
        );
    }

    #[test]
    fn test_least_request_uses_least_request_picker() {
        let (_tx, rx) = watch::channel(least_request());

        // Least-request samples with replacement, so it picks the busy endpoint
        // about a quarter of the time. P2C never would.
        assert!(busy_pick_count(&LbPolicyPicker::new(rx), &busy_and_idle()) > 0);
    }

    #[test]
    fn test_policy_updates_apply_to_the_next_pick() {
        let (tx, rx) = watch::channel(LbPolicy::RoundRobin);
        let picker = LbPolicyPicker::new(rx);
        let ready = busy_and_idle();
        assert_eq!(busy_pick_count(&picker, &ready), 0);

        tx.send_replace(least_request());
        assert!(busy_pick_count(&picker, &ready) > 0);

        tx.send_replace(LbPolicy::RoundRobin);
        assert_eq!(busy_pick_count(&picker, &ready), 0);
    }

    fn weighted(addr: EndpointAddress) -> (EndpointAddress, WeightedEndpoint) {
        let member =
            WeightedEndpoint::new(crate::client::endpoint::XdsEndpoint::new(addr.clone()), 1);
        (addr, member)
    }

    fn members_changed(
        picker: &LbPolicyPicker,
        members: &IndexMap<EndpointAddress, WeightedEndpoint>,
    ) {
        <LbPolicyPicker as ChannelPicker<MockChannel, Request<()>>>::on_members_changed(
            picker, members,
        );
    }

    #[test]
    fn custom_decisions_only_delegate_on_fallback() {
        use crate::client::loadbalance::pickers::custom::CustomPicker;
        use crate::{EndpointPicker, PickContext, PickDecision, ReadyEndpoints};

        struct ByRequest;
        impl EndpointPicker for ByRequest {
            fn pick(&self, ctx: &PickContext<'_>, _: &ReadyEndpoints<'_>) -> PickDecision {
                assert_eq!(ctx.uri().path(), "/svc/Method");
                ctx.extensions()
                    .get::<PickDecision>()
                    .cloned()
                    .unwrap_or(PickDecision::Fallback)
            }
        }

        let (tx, rx) = watch::channel(LbPolicy::RoundRobin);
        let picker = CustomPicker {
            picker: Arc::new(ByRequest),
            fallback: LbPolicyPicker::new(rx),
        };
        let ready = busy_and_idle();
        let busy = ready.get_index(0).unwrap().0.clone();
        let mut req = Request::builder().uri("/svc/Method").body(()).unwrap();
        for (decision, expected_load) in [
            (PickDecision::Endpoint(busy.clone()), Some(100)),
            (
                PickDecision::Endpoint(EndpointAddress::new("not-ready", 80)),
                None,
            ),
            (PickDecision::Unavailable, None),
            (PickDecision::Fallback, Some(0)),
        ] {
            req.extensions_mut().insert(decision);
            assert_eq!(picker.pick(&req, &ready).map(Load::load), expected_load);
        }

        // A CDS switch must use the membership forwarded to the fallback picker.
        <CustomPicker<_> as ChannelPicker<MockChannel, Request<()>>>::on_members_changed(
            &picker,
            &IndexMap::from([weighted(busy)]),
        );
        tx.send_replace(LbPolicy::RingHash(
            crate::xds::resource::cluster::RingHashSettings::validate(None).unwrap(),
        ));
        assert_eq!(picker.pick(&req, &ready).unwrap().load(), 100);
    }

    #[test]
    fn switching_to_ring_hash_seeds_and_tracks_eds_membership() {
        use crate::xds::resource::cluster::RingHashSettings;

        let ready = busy_and_idle();
        let busy = ready.get_index(0).unwrap().0.clone();
        let idle = ready.get_index(1).unwrap().0.clone();
        let ring = LbPolicy::RingHash(RingHashSettings::validate(None).unwrap());
        let req = Request::new(());
        for initial in [LbPolicy::RoundRobin, least_request()] {
            let (tx, rx) = watch::channel(initial);
            let picker = LbPolicyPicker::new(rx);
            members_changed(&picker, &IndexMap::from([weighted(busy.clone())]));
            tx.send_replace(ring);
            assert_eq!(picker.pick(&req, &ready).unwrap().load(), 100);
            members_changed(&picker, &IndexMap::from([weighted(idle.clone())]));
            assert_eq!(picker.pick(&req, &ready).unwrap().load(), 0);

            tx.send_replace(initial);
            picker.pick(&req, &ready).unwrap();
            assert!(picker.ring.load().is_none());
            members_changed(&picker, &IndexMap::from([weighted(busy.clone())]));
            tx.send_replace(ring);
            assert_eq!(picker.pick(&req, &ready).unwrap().load(), 100);
        }
    }

    #[test]
    fn changing_ring_bounds_rebuilds_without_an_eds_update() {
        use crate::client::route::RouteDecision;
        use crate::xds::resource::cluster::RingHashSettings;
        use envoy_types::pb::envoy::config::cluster::v3::cluster;
        use envoy_types::pb::google::protobuf::UInt64Value;

        let ready = busy_and_idle();
        let (tx, rx) = watch::channel(LbPolicy::RingHash(
            RingHashSettings::validate(None).unwrap(),
        ));
        let picker = LbPolicyPicker::new(rx);
        members_changed(&picker, &ready.keys().cloned().map(weighted).collect());
        let mut req = Request::new(());
        req.extensions_mut().insert(RouteDecision {
            cluster: "c".into(),
            request_hash: Some(xxhash_rust::xxh64::xxh64(b"127.0.0.1:8081_0", 0)),
            retry_config: None,
            max_stream_duration: None,
            cluster_ref: None,
            cluster_cds: None,
        });
        assert_eq!(picker.pick(&req, &ready).unwrap().load(), 0);

        // A one-entry ring contains only the first member, even for this exact
        // hash of the second member's first virtual node.
        let config = cluster::RingHashLbConfig {
            minimum_ring_size: Some(UInt64Value { value: 1 }),
            maximum_ring_size: Some(UInt64Value { value: 1 }),
            ..Default::default()
        };
        tx.send_replace(LbPolicy::RingHash(
            RingHashSettings::validate(Some(cluster::LbConfig::RingHashLbConfig(config))).unwrap(),
        ));
        assert_eq!(picker.pick(&req, &ready).unwrap().load(), 100);
    }
}
