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

//! Cluster load-balancing policy (CDS) and ring-hash / least-request config
//! validation.

use envoy_types::pb::envoy::config::cluster::v3::{LoadBalancingPolicy, cluster};
use envoy_types::pb::envoy::extensions::load_balancing_policies::{
    least_request::v3::LeastRequest,
    ring_hash::v3::{RingHash, ring_hash},
    round_robin::v3::RoundRobin,
};
use envoy_types::pb::google::protobuf::{Any, UInt32Value, UInt64Value};
use prost::Name;
use xds_client::Error;

/// Load balancing policies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LbPolicy {
    RoundRobin,
    /// Least-request (gRFC A48), carrying the validated choice count.
    LeastRequest(LeastRequestSettings),
    /// Ring-hash (gRFC A42), carrying the validated ring bounds.
    RingHash(RingHashSettings),
}

impl LbPolicy {
    /// gRFC A52: select the first supported extension. Only an unrecognized
    /// type permits fallback; malformed entries or supported configs NACK.
    pub(super) fn from_extensions(policy: LoadBalancingPolicy) -> xds_client::Result<Self> {
        if policy.policies.is_empty() {
            return Err(Error::Validation(
                "load_balancing_policy.policies is empty".into(),
            ));
        }
        for (i, entry) in policy.policies.into_iter().enumerate() {
            let ext = entry.typed_extension_config.ok_or_else(|| {
                Error::Validation(format!(
                    "load_balancing_policy.policies[{i}] missing typed_extension_config"
                ))
            })?;
            let any = ext.typed_config.ok_or_else(|| {
                Error::Validation(format!(
                    "load_balancing_policy.policies[{i}] missing typed_config"
                ))
            })?;
            if any.type_url == RoundRobin::type_url() {
                decode::<RoundRobin>(&any)?;
                return Ok(Self::RoundRobin);
            }
            if any.type_url == LeastRequest::type_url() {
                let config = decode::<LeastRequest>(&any)?;
                return LeastRequestSettings::from_choice_count(config.choice_count)
                    .map(Self::LeastRequest);
            }
            if any.type_url == RingHash::type_url() {
                return RingHashSettings::from_extension(decode(&any)?).map(Self::RingHash);
            }
        }
        Err(Error::Validation(
            "no supported policy in load_balancing_policy".into(),
        ))
    }
}

fn decode<M: Name + Default>(any: &Any) -> xds_client::Result<M> {
    M::decode(any.value.as_slice())
        .map_err(|e| Error::Validation(format!("failed to decode {}: {e}", any.type_url)))
}

/// Validated gRFC A48 least-request config from legacy CDS or an A52 extension.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LeastRequestSettings {
    choice_count: u32,
}

/// gRFC A48 `choice_count` bounds. An unset count defaults to the minimum, a
/// smaller one is rejected and a larger one is clamped to the maximum.
const LEAST_REQUEST_MIN_CHOICE_COUNT: u32 = 2;
const LEAST_REQUEST_MAX_CHOICE_COUNT: u32 = 10;

impl Default for LeastRequestSettings {
    fn default() -> Self {
        Self {
            choice_count: LEAST_REQUEST_MIN_CHOICE_COUNT,
        }
    }
}

impl LeastRequestSettings {
    pub(crate) fn choice_count(&self) -> u32 {
        self.choice_count
    }

    /// Validate a Cluster's `lb_config` oneof as `least_request_lb_config`
    /// (gRFC A48).
    pub(crate) fn validate(lb_config: Option<cluster::LbConfig>) -> xds_client::Result<Self> {
        match lb_config {
            Some(cluster::LbConfig::LeastRequestLbConfig(c)) => {
                Self::from_choice_count(c.choice_count)
            }
            _ => Ok(Self::default()),
        }
    }

    fn from_choice_count(choice_count: Option<UInt32Value>) -> xds_client::Result<Self> {
        let choice_count = choice_count.map_or(LEAST_REQUEST_MIN_CHOICE_COUNT, |v| v.value);
        if choice_count < LEAST_REQUEST_MIN_CHOICE_COUNT {
            return Err(Error::Validation(format!(
                "least_request choice_count ({choice_count}) is below the minimum of \
                 {LEAST_REQUEST_MIN_CHOICE_COUNT}"
            )));
        }

        Ok(LeastRequestSettings {
            choice_count: choice_count.min(LEAST_REQUEST_MAX_CHOICE_COUNT),
        })
    }
}

/// Validated gRFC A42 ring bounds from legacy CDS or an A52 extension.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RingHashSettings {
    min_ring_size: u64,
    max_ring_size: u64,
}

/// gRFC A42 ring-hash sizing. `minimum_ring_size` defaults to 1024 and
/// `maximum_ring_size` to the 8M ceiling when unset; both are then clamped to
/// the local cap of 4096, and any configured value above the ceiling is
/// rejected. Defaulting an unset max to the ceiling (rather than directly to
/// the cap) keeps the `min > max` check from rejecting a `min` in the
/// `(cap, ceiling]` range when `max` is unset.
pub(crate) const RING_HASH_DEFAULT_MIN_SIZE: u64 = 1024;
pub(crate) const RING_HASH_SIZE_CAP: u64 = 4096;
pub(crate) const RING_HASH_SIZE_CEILING: u64 = 8 * 1024 * 1024;

impl RingHashSettings {
    pub(crate) fn min_ring_size(&self) -> u64 {
        self.min_ring_size
    }

    pub(crate) fn max_ring_size(&self) -> u64 {
        self.max_ring_size
    }

    /// Validate a Cluster's `lb_config` oneof as `ring_hash_lb_config` (gRFC
    /// A42).
    ///
    /// Rejects a `hash_function` other than `XX_HASH`, any ring size above the
    /// 8M ceiling, and `min_ring_size > max_ring_size`. Unset sizes take the
    /// defaults (1024 / 8M); the resolved bounds are then clamped to the local
    /// cap.
    pub(crate) fn validate(lb_config: Option<cluster::LbConfig>) -> xds_client::Result<Self> {
        use cluster::ring_hash_lb_config::HashFunction;
        let (min_field, max_field, hash_function) = match lb_config {
            Some(cluster::LbConfig::RingHashLbConfig(c)) => {
                (c.minimum_ring_size, c.maximum_ring_size, c.hash_function)
            }
            // No ring_hash_lb_config → defaults (XX_HASH is the proto default).
            _ => (None, None, HashFunction::XxHash as i32),
        };

        match HashFunction::try_from(hash_function) {
            Ok(HashFunction::XxHash) => {}
            Ok(other) => {
                return Err(Error::Validation(format!(
                    "unsupported ring_hash hash function: {}",
                    other.as_str_name()
                )));
            }
            Err(_) => {
                return Err(Error::Validation(format!(
                    "unknown ring_hash hash function: {hash_function}"
                )));
            }
        }

        Self::from_sizes(min_field, max_field)
    }

    fn from_extension(config: RingHash) -> xds_client::Result<Self> {
        // The extension's enum is distinct from the legacy enum: 0 is DEFAULT_HASH.
        use ring_hash::HashFunction::{DefaultHash, XxHash};
        if !matches!(
            ring_hash::HashFunction::try_from(config.hash_function),
            Ok(DefaultHash | XxHash)
        ) {
            return Err(Error::Validation(format!(
                "unsupported ring_hash hash function: {}",
                config.hash_function
            )));
        }
        Self::from_sizes(config.minimum_ring_size, config.maximum_ring_size)
    }

    fn from_sizes(
        min_field: Option<UInt64Value>,
        max_field: Option<UInt64Value>,
    ) -> xds_client::Result<Self> {
        let min = min_field.map_or(RING_HASH_DEFAULT_MIN_SIZE, |v| v.value);
        let max = max_field.map_or(RING_HASH_SIZE_CEILING, |v| v.value);
        if min == 0 || max == 0 {
            return Err(Error::Validation(
                "ring_hash ring sizes must be greater than zero".into(),
            ));
        }
        if min > RING_HASH_SIZE_CEILING || max > RING_HASH_SIZE_CEILING {
            return Err(Error::Validation(format!(
                "ring_hash ring size exceeds the maximum of {RING_HASH_SIZE_CEILING} \
                 (min_ring_size={min}, max_ring_size={max})"
            )));
        }
        // Checked on the resolved sizes before the cap is applied.
        if min > max {
            return Err(Error::Validation(format!(
                "ring_hash min_ring_size ({min}) is greater than max_ring_size ({max})"
            )));
        }

        Ok(RingHashSettings {
            min_ring_size: min.min(RING_HASH_SIZE_CAP),
            max_ring_size: max.min(RING_HASH_SIZE_CAP),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::load_balancing_policy;
    use envoy_types::pb::envoy::config::core::v3::RuntimeDouble;
    use envoy_types::util::pack_any;

    fn extensions(configs: impl IntoIterator<Item = Any>) -> xds_client::Result<LbPolicy> {
        LbPolicy::from_extensions(load_balancing_policy(configs))
    }

    #[test]
    fn a52_selects_first_supported_policy() {
        let unsupported = [
            "envoy.extensions.load_balancing_policies.wrr_locality.v3.WrrLocality",
            "envoy.extensions.load_balancing_policies.pick_first.v3.PickFirst",
            "envoy.extensions.load_balancing_policies.maglev.v3.Maglev",
            "envoy.extensions.load_balancing_policies.client_side_weighted_round_robin.v3.ClientSideWeightedRoundRobin",
            "xds.type.v3.TypedStruct",
            "udpa.type.v1.TypedStruct",
        ].map(|name| Any { type_url: format!("type.googleapis.com/{name}"), value: vec![0xff] });
        assert!(matches!(
            extensions(unsupported.clone()),
            Err(Error::Validation(_))
        ));
        let rr = pack_any(RoundRobin::default());
        assert_eq!(
            extensions(unsupported.into_iter().chain([rr.clone()])).unwrap(),
            LbPolicy::RoundRobin
        );
        assert_eq!(
            extensions([pack_any(RingHash::default()), rr]).unwrap(),
            LbPolicy::RingHash(RingHashSettings::validate(None).unwrap())
        );
    }

    #[test]
    fn a52_rejects_malformed_entries_without_falling_through() {
        use envoy_types::pb::envoy::config::cluster::v3::load_balancing_policy::Policy;
        for entry in [
            Policy::default(),
            Policy {
                typed_extension_config: Some(Default::default()),
            },
        ] {
            let mut list = load_balancing_policy([pack_any(RoundRobin::default())]);
            list.policies.insert(0, entry);
            assert!(matches!(
                LbPolicy::from_extensions(list),
                Err(Error::Validation(_))
            ));
        }
        for type_url in [
            RoundRobin::type_url(),
            LeastRequest::type_url(),
            RingHash::type_url(),
        ] {
            let malformed = Any {
                type_url,
                value: vec![0xff],
            };
            assert!(matches!(
                extensions([malformed, pack_any(RoundRobin::default())]),
                Err(Error::Validation(_))
            ));
        }
    }

    #[test]
    fn a52_least_request_validates_choice_count() {
        for (count, expected) in [
            (None, Some(2)),
            (Some(6), Some(6)),
            (Some(11), Some(10)),
            (Some(1), None),
        ] {
            let config = LeastRequest {
                choice_count: count.map(|value| UInt32Value { value }),
                ..Default::default()
            };
            let result = extensions([pack_any(config), pack_any(RoundRobin::default())]);
            match expected {
                Some(choice_count) => assert_eq!(
                    result.unwrap(),
                    LbPolicy::LeastRequest(LeastRequestSettings { choice_count })
                ),
                None => assert!(matches!(result, Err(Error::Validation(_)))),
            }
        }
    }

    #[test]
    fn a52_ring_hash_uses_extension_hash_function_numbers() {
        use ring_hash::HashFunction::*;
        for (function, supported) in [
            (DefaultHash as i32, true),
            (XxHash as i32, true),
            (MurmurHash2 as i32, false),
            (99, false),
        ] {
            let ring = RingHash {
                hash_function: function,
                ..Default::default()
            };
            let result = extensions([pack_any(ring), pack_any(RoundRobin::default())]);
            if supported {
                assert!(matches!(result, Ok(LbPolicy::RingHash(_))));
            } else {
                assert!(matches!(result, Err(Error::Validation(_))));
            }
        }
    }

    #[test]
    fn a52_ring_hash_validates_bounds_before_clamping() {
        for (min, max, expected) in [
            (None, None, Some((1024, 4096))),
            (Some(32), Some(64), Some((32, 64))),
            (Some(RING_HASH_SIZE_CEILING), None, Some((4096, 4096))),
            (Some(0), None, None),
            (None, Some(0), None),
            (Some(RING_HASH_SIZE_CEILING + 1), None, None),
            (None, Some(RING_HASH_SIZE_CEILING + 1), None),
            (Some(6000), Some(5000), None),
        ] {
            let ring = RingHash {
                minimum_ring_size: min.map(ring_size),
                maximum_ring_size: max.map(ring_size),
                ..Default::default()
            };
            let result = extensions([pack_any(ring), pack_any(RoundRobin::default())]);
            match expected {
                Some((min_ring_size, max_ring_size)) => assert_eq!(
                    result.unwrap(),
                    LbPolicy::RingHash(RingHashSettings {
                        min_ring_size,
                        max_ring_size
                    })
                ),
                None => assert!(matches!(result, Err(Error::Validation(_)))),
            }
        }
    }

    fn ring_size(value: u64) -> UInt64Value {
        UInt64Value { value }
    }

    fn lb_config(config: cluster::RingHashLbConfig) -> Option<cluster::LbConfig> {
        Some(cluster::LbConfig::RingHashLbConfig(config))
    }

    fn least_request_config(choice_count: Option<u32>) -> Option<cluster::LbConfig> {
        Some(cluster::LbConfig::LeastRequestLbConfig(
            cluster::LeastRequestLbConfig {
                choice_count: choice_count.map(|value| UInt32Value { value }),
                ..Default::default()
            },
        ))
    }

    fn choice_count(config: Option<cluster::LbConfig>) -> u32 {
        LeastRequestSettings::validate(config)
            .unwrap()
            .choice_count()
    }

    #[test]
    fn least_request_defaults_to_two_choices() {
        assert_eq!(choice_count(None), 2);
        assert_eq!(choice_count(least_request_config(None)), 2);
        assert_eq!(LeastRequestSettings::default().choice_count(), 2);
        // A config for another policy is not a least_request_lb_config.
        assert_eq!(
            choice_count(lb_config(cluster::RingHashLbConfig::default())),
            2
        );
    }

    #[test]
    fn least_request_accepts_choice_count_within_bounds() {
        for count in [2, 5, 10] {
            assert_eq!(choice_count(least_request_config(Some(count))), count);
        }
    }

    #[test]
    fn least_request_clamps_choice_count_to_ten() {
        for count in [11, 1000, u32::MAX] {
            assert_eq!(choice_count(least_request_config(Some(count))), 10);
        }
    }

    #[test]
    fn least_request_rejects_choice_count_below_two() {
        for count in [0, 1] {
            let err =
                LeastRequestSettings::validate(least_request_config(Some(count))).unwrap_err();
            assert!(err.to_string().contains("below the minimum"), "{err}");
        }
    }

    #[test]
    fn least_request_ignores_weighted_algorithm_fields() {
        let settings = LeastRequestSettings::validate(Some(
            cluster::LbConfig::LeastRequestLbConfig(cluster::LeastRequestLbConfig {
                choice_count: Some(UInt32Value { value: 4 }),
                active_request_bias: Some(RuntimeDouble {
                    default_value: 2.0,
                    runtime_key: String::new(),
                }),
                slow_start_config: Some(Default::default()),
            }),
        ))
        .unwrap();
        assert_eq!(settings.choice_count(), 4);
    }

    #[test]
    fn ring_hash_defaults() {
        // No ring_hash_lb_config → min 1024, max defaults to the cap; XX_HASH
        // is the default hash function.
        let settings = RingHashSettings::validate(None).unwrap();
        assert_eq!(
            settings,
            RingHashSettings {
                min_ring_size: 1024,
                max_ring_size: 4096,
            }
        );
    }

    #[test]
    fn ring_hash_custom_sizes_within_cap() {
        let settings = RingHashSettings::validate(lb_config(cluster::RingHashLbConfig {
            minimum_ring_size: Some(ring_size(2048)),
            maximum_ring_size: Some(ring_size(3000)),
            ..Default::default()
        }))
        .unwrap();
        assert_eq!(
            settings,
            RingHashSettings {
                min_ring_size: 2048,
                max_ring_size: 3000,
            }
        );
    }

    #[test]
    fn ring_hash_sizes_clamped_to_cap() {
        // Sizes within the 8M ceiling but above the local cap clamp to 4096.
        let settings = RingHashSettings::validate(lb_config(cluster::RingHashLbConfig {
            minimum_ring_size: Some(ring_size(100_000)),
            maximum_ring_size: Some(ring_size(100_000)),
            ..Default::default()
        }))
        .unwrap();
        assert_eq!(
            settings,
            RingHashSettings {
                min_ring_size: 4096,
                max_ring_size: 4096,
            }
        );
    }

    #[test]
    fn ring_hash_rejects_non_xx_hash() {
        let err = RingHashSettings::validate(lb_config(cluster::RingHashLbConfig {
            hash_function: cluster::ring_hash_lb_config::HashFunction::MurmurHash2 as i32,
            ..Default::default()
        }))
        .unwrap_err();
        assert!(err.to_string().contains("hash function"));
    }

    #[test]
    fn ring_hash_rejects_zero_size() {
        for (min, max) in [(0, 1024), (0, 0), (1024, 0)] {
            let err = RingHashSettings::validate(lb_config(cluster::RingHashLbConfig {
                minimum_ring_size: Some(ring_size(min)),
                maximum_ring_size: Some(ring_size(max)),
                ..Default::default()
            }))
            .unwrap_err();
            assert!(matches!(err, Error::Validation(_)));
        }
    }

    #[test]
    fn ring_hash_rejects_size_above_ceiling() {
        let err = RingHashSettings::validate(lb_config(cluster::RingHashLbConfig {
            maximum_ring_size: Some(ring_size(8 * 1024 * 1024 + 1)),
            ..Default::default()
        }))
        .unwrap_err();
        assert!(err.to_string().contains("exceeds the maximum"));
    }

    #[test]
    fn ring_hash_rejects_min_greater_than_max() {
        let err = RingHashSettings::validate(lb_config(cluster::RingHashLbConfig {
            minimum_ring_size: Some(ring_size(3000)),
            maximum_ring_size: Some(ring_size(2000)),
            ..Default::default()
        }))
        .unwrap_err();
        assert!(err.to_string().contains("greater than max_ring_size"));
    }

    #[test]
    fn ring_hash_min_above_cap_with_unset_max_is_accepted() {
        // min in (cap, ceiling] with max unset must not NACK: max defaults to
        // 8M, so min <= max, and both then clamp to the cap.
        let settings = RingHashSettings::validate(lb_config(cluster::RingHashLbConfig {
            minimum_ring_size: Some(ring_size(5000)),
            ..Default::default()
        }))
        .unwrap();
        assert_eq!(
            settings,
            RingHashSettings {
                min_ring_size: 4096,
                max_ring_size: 4096,
            }
        );
    }
}
