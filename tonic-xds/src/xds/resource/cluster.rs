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

//! Validated Cluster resource (CDS).

use bytes::Bytes;
use envoy_types::pb::envoy::config::cluster::v3::{Cluster, cluster};
use prost::Message;
use xds_client::resource::TypeUrl;
use xds_client::{Error, Resource};

use super::circuit_breaking::CircuitBreakingConfig;
use super::outlier_detection::OutlierDetectionConfig;
use super::security::{ClusterSecurityConfig, parse_transport_socket};

// Re-exported so other modules keep using the `cluster::LbPolicy` path.
pub(crate) use super::lb_policy::{LbPolicy, LeastRequestSettings, RingHashSettings};

/// Validated Cluster resource.
#[derive(Debug, Clone)]
pub(crate) struct ClusterResource {
    pub name: String,
    /// The EDS service name for endpoint discovery.
    /// If not set, the cluster name is used.
    pub eds_service_name: Option<String>,
    /// The load balancing policy for this cluster.
    pub lb_policy: LbPolicy,
    /// TLS security config parsed from `transport_socket`. `None` means the
    /// cluster uses plaintext connections.
    pub security: Option<ClusterSecurityConfig>,
    /// Circuit-breaking config for the cluster.
    pub circuit_breaking: CircuitBreakingConfig,
    /// Outlier-detection config for the cluster. Defaults to the disabled
    /// config when CDS omits `outlier_detection`.
    pub outlier_detection: OutlierDetectionConfig,
}

impl Resource for ClusterResource {
    type Message = Cluster;

    const TYPE_URL: TypeUrl = TypeUrl::new("type.googleapis.com/envoy.config.cluster.v3.Cluster");

    const ALL_RESOURCES_REQUIRED_IN_SOTW: bool = true;

    fn deserialize(bytes: Bytes) -> xds_client::Result<Self::Message> {
        Cluster::decode(bytes).map_err(Into::into)
    }

    fn name(message: &Self::Message) -> &str {
        &message.name
    }

    fn validate(message: Self::Message) -> xds_client::Result<Self> {
        let name = message.name;
        if name.is_empty() {
            return Err(Error::Validation("cluster name is empty".into()));
        }

        let eds_service_name = message
            .eds_cluster_config
            .map(|eds| eds.service_name)
            .filter(|s| !s.is_empty());

        let lb_policy = if let Some(policy) = message.load_balancing_policy {
            LbPolicy::from_extensions(policy)?
        } else {
            match cluster::LbPolicy::try_from(message.lb_policy) {
                Ok(cluster::LbPolicy::RoundRobin) => LbPolicy::RoundRobin,
                Ok(cluster::LbPolicy::LeastRequest) => {
                    LbPolicy::LeastRequest(LeastRequestSettings::validate(message.lb_config)?)
                }
                Ok(cluster::LbPolicy::RingHash) => {
                    LbPolicy::RingHash(RingHashSettings::validate(message.lb_config)?)
                }
                _ => {
                    return Err(Error::Validation(format!(
                        "unsupported load balancing policy: {}",
                        message.lb_policy
                    )));
                }
            }
        };

        let security = parse_transport_socket(message.transport_socket)?;
        let circuit_breaking = CircuitBreakingConfig::from_proto(message.circuit_breakers.as_ref());
        let outlier_detection =
            OutlierDetectionConfig::from_proto(message.outlier_detection.as_ref())?;

        Ok(ClusterResource {
            name,
            eds_service_name,
            lb_policy,
            security,
            circuit_breaking,
            outlier_detection,
        })
    }
}

impl ClusterResource {
    /// Returns the EDS service name for cascading EDS subscriptions.
    /// Falls back to the cluster name if no EDS service name is set.
    pub(crate) fn eds_service_name(&self) -> &str {
        self.eds_service_name.as_deref().unwrap_or(&self.name)
    }
}

#[cfg(test)]
mod tests {
    use envoy_types::pb::envoy::config::cluster::v3::cluster::EdsClusterConfig;

    use super::*;

    fn make_cluster(name: &str) -> Cluster {
        Cluster {
            name: name.to_string(),
            lb_policy: cluster::LbPolicy::RoundRobin as i32,
            ..Default::default()
        }
    }

    #[test]
    fn test_validate_basic() {
        let cluster = make_cluster("my-cluster");
        let validated = ClusterResource::validate(cluster).expect("should validate");
        assert_eq!(validated.name, "my-cluster");
        assert_eq!(validated.lb_policy, LbPolicy::RoundRobin);
        assert!(validated.eds_service_name.is_none());
        assert_eq!(validated.circuit_breaking, CircuitBreakingConfig::default());
        assert_eq!(
            validated.outlier_detection,
            OutlierDetectionConfig::default()
        );
        assert!(!validated.outlier_detection.is_enabled());
    }

    #[test]
    fn test_outlier_detection_is_parsed_from_cds() {
        use envoy_types::pb::envoy::config::cluster::v3::OutlierDetection;
        use envoy_types::pb::google::protobuf::{Duration as ProtoDuration, UInt32Value};

        let cluster = Cluster {
            outlier_detection: Some(OutlierDetection {
                interval: Some(ProtoDuration {
                    seconds: 5,
                    nanos: 0,
                }),
                enforcing_failure_percentage: Some(UInt32Value { value: 100 }),
                ..Default::default()
            }),
            ..make_cluster("my-cluster")
        };

        let validated = ClusterResource::validate(cluster).unwrap();

        assert_eq!(
            validated.outlier_detection.interval,
            std::time::Duration::from_secs(5)
        );
        assert!(validated.outlier_detection.failure_percentage.is_some());
        assert!(validated.outlier_detection.is_enabled());
    }

    /// A malformed `outlier_detection` has to NACK the whole cluster
    /// rather than silently degrade to the disabled default.
    #[test]
    fn test_invalid_outlier_detection_nacks_the_cluster() {
        use envoy_types::pb::envoy::config::cluster::v3::OutlierDetection;
        use envoy_types::pb::google::protobuf::UInt32Value;

        let cluster = Cluster {
            outlier_detection: Some(OutlierDetection {
                max_ejection_percent: Some(UInt32Value { value: 101 }),
                ..Default::default()
            }),
            ..make_cluster("my-cluster")
        };

        let err = ClusterResource::validate(cluster).unwrap_err();

        assert!(
            err.to_string()
                .contains("outlier_detection.max_ejection_percent"),
            "unexpected error: {err}"
        );
    }

    #[test]
    fn test_eds_service_name_defaults_to_cluster_name() {
        let cluster = make_cluster("my-cluster");
        let validated = ClusterResource::validate(cluster).unwrap();
        assert_eq!(validated.eds_service_name(), "my-cluster");
    }

    #[test]
    fn test_eds_service_name() {
        let cluster = Cluster {
            name: "my-cluster".to_string(),
            eds_cluster_config: Some(EdsClusterConfig {
                service_name: "eds-svc".to_string(),
                ..Default::default()
            }),
            lb_policy: cluster::LbPolicy::RoundRobin as i32,
            ..Default::default()
        };
        let validated = ClusterResource::validate(cluster).unwrap();
        assert_eq!(validated.eds_service_name.as_deref(), Some("eds-svc"));
        assert_eq!(validated.eds_service_name(), "eds-svc");
    }

    #[test]
    fn test_least_request_lb_policy() {
        let cluster = Cluster {
            name: "lr-cluster".to_string(),
            lb_policy: cluster::LbPolicy::LeastRequest as i32,
            ..Default::default()
        };
        let validated = ClusterResource::validate(cluster).unwrap();
        assert_eq!(
            validated.lb_policy,
            LbPolicy::LeastRequest(LeastRequestSettings::default())
        );
    }

    #[test]
    fn test_least_request_choice_count() {
        use envoy_types::pb::google::protobuf::UInt32Value;

        // Detailed config validation is covered in `lb_policy`.
        let least_request = |choice_count| Cluster {
            name: "lr-cluster".to_string(),
            lb_policy: cluster::LbPolicy::LeastRequest as i32,
            lb_config: Some(cluster::LbConfig::LeastRequestLbConfig(
                cluster::LeastRequestLbConfig {
                    choice_count: Some(UInt32Value {
                        value: choice_count,
                    }),
                    ..Default::default()
                },
            )),
            ..Default::default()
        };

        let LbPolicy::LeastRequest(settings) = ClusterResource::validate(least_request(5))
            .unwrap()
            .lb_policy
        else {
            panic!("expected a least-request policy");
        };
        assert_eq!(settings.choice_count(), 5);

        let err = ClusterResource::validate(least_request(1)).unwrap_err();
        assert!(err.to_string().contains("choice_count"));
    }

    #[test]
    fn test_circuit_breaking_config() {
        use envoy_types::pb::envoy::config::cluster::v3::CircuitBreakers;
        use envoy_types::pb::envoy::config::cluster::v3::circuit_breakers::Thresholds;
        use envoy_types::pb::envoy::config::core::v3::RoutingPriority;
        use envoy_types::pb::google::protobuf::UInt32Value;

        let cluster = Cluster {
            name: "cb-cluster".to_string(),
            lb_policy: cluster::LbPolicy::RoundRobin as i32,
            circuit_breakers: Some(CircuitBreakers {
                thresholds: vec![Thresholds {
                    priority: RoutingPriority::Default as i32,
                    max_requests: Some(UInt32Value { value: 7 }),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };

        let validated = ClusterResource::validate(cluster).unwrap();
        assert_eq!(
            validated.circuit_breaking,
            CircuitBreakingConfig {
                max_requests: Some(7),
            },
        );
    }

    #[test]
    fn a52_overrides_unsupported_or_invalid_legacy_policy() {
        use crate::testutil::load_balancing_policy;
        use envoy_types::pb::envoy::extensions::load_balancing_policies::round_robin::v3::RoundRobin;
        use envoy_types::pb::google::protobuf::UInt32Value;
        use envoy_types::util::pack_any;

        for policy in [cluster::LbPolicy::Maglev, cluster::LbPolicy::LeastRequest] {
            let legacy = Cluster {
                lb_policy: policy as i32,
                lb_config: Some(cluster::LbConfig::LeastRequestLbConfig(
                    cluster::LeastRequestLbConfig {
                        choice_count: Some(UInt32Value { value: 1 }),
                        ..Default::default()
                    },
                )),
                ..make_cluster("c")
            };
            assert!(matches!(
                ClusterResource::validate(legacy.clone()),
                Err(Error::Validation(_))
            ));
            let validated = ClusterResource::validate(Cluster {
                load_balancing_policy: Some(load_balancing_policy([pack_any(
                    RoundRobin::default(),
                )])),
                ..legacy
            })
            .unwrap();
            assert_eq!(validated.lb_policy, LbPolicy::RoundRobin);
        }

        let empty = Cluster {
            load_balancing_policy: Some(Default::default()),
            ..make_cluster("c")
        };
        assert!(matches!(
            ClusterResource::validate(empty),
            Err(Error::Validation(_))
        ));
    }

    #[test]
    fn test_unsupported_lb_policy_is_rejected() {
        // A policy we don't support (e.g. MAGLEV) is still NACKed.
        let cluster = Cluster {
            name: "mg-cluster".to_string(),
            lb_policy: cluster::LbPolicy::Maglev as i32,
            ..Default::default()
        };
        let err = ClusterResource::validate(cluster).unwrap_err();
        assert!(
            err.to_string()
                .contains("unsupported load balancing policy")
        );
    }

    #[test]
    fn test_ring_hash_lb_policy() {
        let cluster = Cluster {
            name: "rh-cluster".to_string(),
            lb_policy: cluster::LbPolicy::RingHash as i32,
            ..Default::default()
        };
        let validated = ClusterResource::validate(cluster).unwrap();
        assert_eq!(
            validated.lb_policy,
            LbPolicy::RingHash(RingHashSettings::validate(None).unwrap())
        );
    }

    #[test]
    fn test_validate_empty_name() {
        let cluster = make_cluster("");
        let err = ClusterResource::validate(cluster).unwrap_err();
        assert!(err.to_string().contains("cluster name is empty"));
    }

    #[test]
    fn test_deserialize_roundtrip() {
        let cluster = make_cluster("test");
        let bytes = cluster.encode_to_vec();
        let deserialized = ClusterResource::deserialize(Bytes::from(bytes)).unwrap();
        assert_eq!(ClusterResource::name(&deserialized), "test");
    }
}
