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

//! Least-request channel picker (gRFC A48).

use indexmap::IndexMap;
use tower::load::Load;

use crate::client::endpoint::EndpointAddress;
use crate::client::loadbalance::pickers::ChannelPicker;
use crate::xds::resource::cluster::LeastRequestSettings;

/// Picks the least-loaded of `choice_count` randomly sampled endpoints.
///
/// Endpoints are sampled with replacement. The first sample is the candidate
/// and a later one replaces it only if it has strictly fewer active requests,
/// so ties keep the earlier sample. The `choice_count` comes from the validated
/// [`LeastRequestSettings`], which keeps it within gRFC A48's range of 2 to 10.
pub(crate) struct LeastRequestPicker {
    settings: LeastRequestSettings,
}

impl LeastRequestPicker {
    pub(crate) fn new(settings: LeastRequestSettings) -> Self {
        Self { settings }
    }
}

impl<S, Req> ChannelPicker<S, Req> for LeastRequestPicker
where
    S: Load,
    S::Metric: PartialOrd,
{
    fn pick<'a>(&self, _req: &Req, ready: &'a IndexMap<EndpointAddress, S>) -> Option<&'a S> {
        let len = ready.len();
        if len == 0 {
            return None;
        }
        // Sampling a lone endpoint any number of times still yields it, so skip
        // the sampling and the load reads.
        if len == 1 {
            return ready.get_index(0).map(|(_, s)| s);
        }
        let sample = || ready.get_index(fastrand::usize(..len)).map(|(_, s)| s);

        let mut best = sample()?;
        let mut best_load = best.load();
        for _ in 1..self.settings.choice_count() {
            let candidate = sample()?;
            let load = candidate.load();
            if load < best_load {
                best = candidate;
                best_load = load;
            }
        }
        Some(best)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use envoy_types::pb::envoy::config::cluster::v3::cluster;
    use envoy_types::pb::google::protobuf::UInt32Value;
    use std::collections::HashSet;
    use std::sync::atomic::{AtomicU64, Ordering};

    /// A minimal Load impl for testing. Stores a fixed load value.
    struct MockChannel {
        load: AtomicU64,
    }

    impl MockChannel {
        fn new(load: u64) -> Self {
            Self {
                load: AtomicU64::new(load),
            }
        }
    }

    impl Load for MockChannel {
        type Metric = u64;
        fn load(&self) -> Self::Metric {
            self.load.load(Ordering::Relaxed)
        }
    }

    fn addr(port: u16) -> EndpointAddress {
        EndpointAddress::new("127.0.0.1", port)
    }

    /// Settings with the given `choice_count`, validated the way CDS does.
    fn settings(choice_count: u32) -> LeastRequestSettings {
        let config = cluster::LbConfig::LeastRequestLbConfig(cluster::LeastRequestLbConfig {
            choice_count: Some(UInt32Value {
                value: choice_count,
            }),
            ..Default::default()
        });
        LeastRequestSettings::validate(Some(config)).unwrap()
    }

    /// Two endpoints: one with load 100 and one idle.
    fn busy_and_idle() -> IndexMap<EndpointAddress, MockChannel> {
        let mut ready = IndexMap::new();
        ready.insert(addr(8080), MockChannel::new(100));
        ready.insert(addr(8081), MockChannel::new(0));
        ready
    }

    fn busy_pick_count(
        picker: &LeastRequestPicker,
        ready: &IndexMap<EndpointAddress, MockChannel>,
        picks: usize,
    ) -> usize {
        (0..picks)
            .filter(|_| picker.pick(&(), ready).unwrap().load() == 100)
            .count()
    }

    #[test]
    fn test_pick_empty_returns_none() {
        let ready: IndexMap<EndpointAddress, MockChannel> = IndexMap::new();
        assert!(
            LeastRequestPicker::new(settings(2))
                .pick(&(), &ready)
                .is_none()
        );
    }

    #[test]
    fn test_pick_single_returns_only_endpoint() {
        let mut ready = IndexMap::new();
        ready.insert(addr(8080), MockChannel::new(42));

        let picked = LeastRequestPicker::new(settings(4))
            .pick(&(), &ready)
            .unwrap();
        assert_eq!(picked.load(), 42);
    }

    #[test]
    fn test_pick_samples_with_replacement() {
        // The busy endpoint is picked only when every sample lands on it:
        // (1/2)^2 of the time. Sampling without replacement (as P2C does) would
        // never pick it.
        let busy = busy_pick_count(
            &LeastRequestPicker::new(settings(2)),
            &busy_and_idle(),
            10_000,
        );
        assert!((1_500..3_500).contains(&busy), "busy picked {busy}/10000");
    }

    #[test]
    fn test_pick_larger_choice_count_avoids_busy_endpoint() {
        // (1/2)^10 of the time, i.e. about once per 1000 picks.
        let busy = busy_pick_count(
            &LeastRequestPicker::new(settings(10)),
            &busy_and_idle(),
            1_000,
        );
        assert!(busy <= 50, "busy picked {busy}/1000");
    }

    #[test]
    fn test_pick_larger_choice_count_lowers_picked_load() {
        let mut ready = IndexMap::new();
        for port in 0..10u16 {
            ready.insert(addr(8080 + port), MockChannel::new(port as u64));
        }

        let mean_load = |choice_count| {
            let picker = LeastRequestPicker::new(settings(choice_count));
            let total: u64 = (0..2_000)
                .map(|_| picker.pick(&(), &ready).unwrap().load())
                .sum();
            total as f64 / 2_000.0
        };

        // Expected means are ~2.85 for 2 choices and ~0.49 for 10.
        assert!(mean_load(10) < mean_load(2));
    }

    #[test]
    fn test_pick_equal_load_spreads_across_all_endpoints() {
        let mut ready = IndexMap::new();
        for port in 8080..8085 {
            ready.insert(addr(port), MockChannel::new(5));
        }

        let picker = LeastRequestPicker::new(settings(2));
        let seen: HashSet<usize> = (0..1_000)
            .map(|_| {
                let picked = picker.pick(&(), &ready).unwrap();
                ready
                    .values()
                    .position(|s| std::ptr::eq(s, picked))
                    .unwrap()
            })
            .collect();
        assert_eq!(seen.len(), 5, "ties must not favor a fixed endpoint");
    }
}
