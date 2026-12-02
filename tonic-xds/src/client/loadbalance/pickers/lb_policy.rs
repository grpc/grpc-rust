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

use indexmap::IndexMap;
use tokio::sync::watch;
use tower::load::Load;

use crate::client::endpoint::EndpointAddress;
use crate::client::loadbalance::pickers::ChannelPicker;
use crate::client::loadbalance::pickers::least_request::LeastRequestPicker;
use crate::client::loadbalance::pickers::p2c::P2cPicker;
use crate::xds::resource::cluster::LbPolicy;

/// Dispatches each pick to the picker for the cluster's current [`LbPolicy`].
///
/// The policy is read on every pick, so a CDS update takes effect on the next
/// request without rebuilding the balancer.
pub(crate) struct LbPolicyPicker {
    policy: watch::Receiver<LbPolicy>,
}

impl LbPolicyPicker {
    pub(crate) fn new(policy: watch::Receiver<LbPolicy>) -> Self {
        Self { policy }
    }
}

impl<S, Req> ChannelPicker<S, Req> for LbPolicyPicker
where
    S: Load,
    S::Metric: PartialOrd,
{
    fn pick<'a>(&self, req: &Req, ready: &'a IndexMap<EndpointAddress, S>) -> Option<&'a S> {
        let policy = *self.policy.borrow();
        match policy {
            LbPolicy::LeastRequest(settings) => {
                LeastRequestPicker::new(settings.choice_count()).pick(req, ready)
            }
            // Ring-hash is rejected at CDS until its picker is wired in here.
            LbPolicy::RoundRobin | LbPolicy::RingHash(_) => P2cPicker.pick(req, ready),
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
        (0..1_000)
            .filter(|_| picker.pick(&(), ready).unwrap().load() == 100)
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
}
