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

use grpc::__unstable::client::load_balancing::ParsedLbConfig;
use grpc::__unstable::client::load_balancing::least_request::POLICY_NAME as LEAST_REQUEST_POLICY_NAME;
use grpc::__unstable::client::load_balancing::round_robin::POLICY_NAME as ROUND_ROBIN_POLICY_NAME;
use protobuf::Parse;
use serde_json::Value;
use serde_json::json;
use xds_client::Error;
use xds_client::Resource;
use xds_client::resource::TypeUrl;

use super::lb_policy_registry::XdsLbPolicyRegistry;
use super::lb_policy_registry::least_request_config_json;
use crate::generated::envoy_config_cluster_v3_cluster_proto::Cluster;
use crate::generated::envoy_config_cluster_v3_cluster_proto::cluster::ClusterDiscoveryTypeOneof;
use crate::generated::envoy_config_cluster_v3_cluster_proto::cluster::DiscoveryType;
use crate::generated::envoy_config_cluster_v3_cluster_proto::cluster::LbConfigOneof;
use crate::generated::envoy_config_cluster_v3_cluster_proto::cluster::LbPolicy;
use crate::generated::envoy_config_core_v3_base_proto::RoutingPriority;
use crate::generated::envoy_extensions_clusters_aggregate_v3_cluster_proto::ClusterConfig as AggregateClusterConfig;
use crate::load_balancing::wrr_locality::POLICY_NAME as WRR_LOCALITY_POLICY_NAME;

/// Default limit on concurrent in-flight requests per cluster (gRFC A32).
pub(crate) const DEFAULT_MAX_CONCURRENT_REQUESTS: u32 = 1024;

/// Extension name and `typed_config` type for gRFC A37 aggregate clusters.
const AGGREGATE_CLUSTER_NAME: &str = "envoy.clusters.aggregate";
const AGGREGATE_CLUSTER_CONFIG_TYPE_URL: &str =
    "type.googleapis.com/envoy.extensions.clusters.aggregate.v3.ClusterConfig";

/// Returns the default gRPC LB policy config array for a cluster (gRFC A52):
/// `xds_wrr_locality_experimental` wrapping `round_robin`.
pub(crate) fn default_lb_policy_config() -> Vec<Value> {
    wrap_in_wrr_locality(json!([{ ROUND_ROBIN_POLICY_NAME: {} }]))
}

fn wrap_in_wrr_locality(child_policy: Value) -> Vec<Value> {
    vec![json!({
        WRR_LOCALITY_POLICY_NAME: {
            "childPolicy": child_policy
        }
    })]
}

// TODO: model `transport_socket` (security, consumed by `xds_cluster_impl`
// once `XdsCredentials` exists) and LRS config (`lrs_server`,
// `lrs_report_endpoint_metrics`).
/// Validated Cluster resource.
///
/// Models the discovery mechanism (gRFC A27/A37), circuit-breaking limits
/// (gRFC A32), and gRPC LB policy configuration (gRFC A52).
#[derive(Debug, Clone)]
pub(crate) struct ClusterResource {
    pub(crate) name: String,
    pub(crate) discovery: ClusterDiscovery,
    /// Circuit-breaking limit on concurrent in-flight requests (gRFC A32).
    pub(crate) max_concurrent_requests: u32,
    /// Validated gRPC `LoadBalancingConfig` JSON array (gRFC A52).
    pub(crate) lb_policy_config: Vec<Value>,
}

/// How a cluster's endpoints are discovered, mirroring the
/// `Cluster.cluster_discovery_type` oneof plus the `envoy.clusters.aggregate`
/// custom cluster type extension (gRFC A37).
///
/// `STATIC`, `STRICT_DNS`, and `ORIGINAL_DST` are not supported: they have no
/// gRPC xDS use case.
#[derive(Debug, Clone)]
pub(crate) enum ClusterDiscovery {
    /// Endpoints are discovered via EDS.
    Eds {
        /// The EDS resource name to watch. When the CDS resource left
        /// `eds_service_name` unset, it is resolved to the cluster name.
        eds_service_name: String,
        /// `eds_service_name` exactly as set in the CDS resource (empty if
        /// unset). Needed for LRS.
        raw_eds_service_name: String,
    },
    /// Endpoints are discovered via DNS resolution of a single target.
    LogicalDns { hostname: String, port: u16 },
    /// This is an aggregate cluster (gRFC A37): traffic falls over across
    /// `children` in priority order. Each child is itself a top-level cluster
    /// resolved independently (see `crate::xds_config::XdsConfig::clusters`).
    Aggregate { children: Vec<String> },
}

impl Resource for ClusterResource {
    type Message = Cluster;

    const TYPE_URL: TypeUrl = TypeUrl::new("type.googleapis.com/envoy.config.cluster.v3.Cluster");

    const ALL_RESOURCES_REQUIRED_IN_SOTW: bool = true;

    fn deserialize(bytes: bytes::Bytes) -> xds_client::Result<Self::Message> {
        Cluster::parse(&bytes)
            .map_err(|e| Error::Validation(format!("failed to decode Cluster: {e}")))
    }

    fn name(message: &Self::Message) -> &str {
        message.name().to_str().unwrap_or_default()
    }

    fn validate(message: Self::Message) -> xds_client::Result<Self> {
        let name: String = message.name().to_str().unwrap_or_default().to_string();
        if name.is_empty() {
            return Err(Error::Validation("cluster name is empty".into()));
        }

        let discovery = match message.cluster_discovery_type() {
            ClusterDiscoveryTypeOneof::Type(DiscoveryType::Eds) => {
                validate_eds_discovery(&message, &name)?
            }
            ClusterDiscoveryTypeOneof::Type(DiscoveryType::LogicalDns) => {
                validate_logical_dns_discovery(&message)?
            }
            ClusterDiscoveryTypeOneof::ClusterType(custom)
                if custom.name().to_str().unwrap_or_default() == AGGREGATE_CLUSTER_NAME =>
            {
                validate_aggregate_discovery(custom)?
            }
            other => {
                return Err(Error::Validation(format!(
                    "unsupported cluster discovery type: {other:?}"
                )));
            }
        };

        let max_concurrent_requests = extract_max_concurrent_requests(&message);
        let lb_policy_config = validate_lb_policy_config(&message)?;

        Ok(ClusterResource {
            name,
            discovery,
            max_concurrent_requests,
            lb_policy_config,
        })
    }
}

/// Converts and validates the cluster's LB policy configuration (gRFC A52).
///
/// If `Cluster.load_balancing_policy` is set, it takes precedence over the
/// legacy `lb_policy` and `lb_config` fields and is converted through
/// [`XdsLbPolicyRegistry`]. Otherwise, legacy `lb_policy` (`ROUND_ROBIN` or
/// `LEAST_REQUEST`) and `lb_config` are converted for backward compatibility.
///
/// In both cases, the resulting gRPC `LoadBalancingConfig` JSON array is
/// validated against the gRPC LB policy registry via [`ParsedLbConfig`].
fn validate_lb_policy_config(message: &Cluster) -> xds_client::Result<Vec<Value>> {
    // Ensure xDS LB policies (such as `xds_wrr_locality_experimental`) are
    // registered in `GLOBAL_LB_REGISTRY` before validating the converted JSON.
    crate::load_balancing::register();

    let lb_policy_config = if let Some(load_balancing_policy) = message.load_balancing_policy_opt()
    {
        XdsLbPolicyRegistry::global()
            .convert_to_service_config(load_balancing_policy)
            .map_err(Error::Validation)?
    } else {
        convert_legacy_lb_policy(message)?
    };

    serde_json::from_value::<ParsedLbConfig>(Value::Array(lb_policy_config.clone()))
        .map_err(|e| Error::Validation(format!("invalid cluster lb_policy_config: {e}")))?;

    Ok(lb_policy_config)
}

fn convert_legacy_lb_policy(message: &Cluster) -> xds_client::Result<Vec<Value>> {
    match message.lb_policy() {
        LbPolicy::RoundRobin => Ok(default_lb_policy_config()),
        LbPolicy::LeastRequest => {
            let choice_count = match message.lb_config() {
                LbConfigOneof::LeastRequestLbConfig(cfg) => {
                    cfg.choice_count_opt().map(|v| v.value())
                }
                _ => None,
            };
            let lr_config = least_request_config_json(choice_count).map_err(Error::Validation)?;
            Ok(wrap_in_wrr_locality(json!([{
                LEAST_REQUEST_POLICY_NAME: lr_config
            }])))
        }
        other => Err(Error::Validation(format!(
            "unsupported cluster lb_policy: {other:?}"
        ))),
    }
}

/// Extracts `max_concurrent_requests` from `Cluster.circuit_breakers` per gRFC A32:
/// uses `max_requests` from the first `Thresholds` entry with `DEFAULT`
/// priority, or [`DEFAULT_MAX_CONCURRENT_REQUESTS`] if absent or unset.
fn extract_max_concurrent_requests(message: &Cluster) -> u32 {
    if !message.has_circuit_breakers() {
        return DEFAULT_MAX_CONCURRENT_REQUESTS;
    }
    message
        .circuit_breakers()
        .thresholds()
        .iter()
        .find(|t| t.priority() == RoutingPriority::Default)
        .and_then(|t| t.max_requests_opt().map(|v| v.value()))
        .unwrap_or(DEFAULT_MAX_CONCURRENT_REQUESTS)
}

fn validate_eds_discovery(
    message: &Cluster,
    cluster_name: &str,
) -> xds_client::Result<ClusterDiscovery> {
    let eds_cluster_config = message.eds_cluster_config();

    // Per gRFC A27: eds_config must be set, and must point at ADS or Self.
    if !eds_cluster_config.has_eds_config() {
        return Err(Error::Validation(
            "CDS's EDS config source is not set".into(),
        ));
    }
    let config_source = eds_cluster_config.eds_config();
    if !config_source.has_ads() && !config_source.has_self() {
        return Err(Error::Validation(
            "CDS's EDS config source is not ADS or Self".into(),
        ));
    }

    let raw_eds_service_name = eds_cluster_config
        .service_name()
        .to_str()
        .unwrap_or_default();
    let eds_service_name = if raw_eds_service_name.is_empty() {
        // Per gRFC A47, `xdstp:`-scheme (federation) cluster names must set an
        // explicit EDS service name rather than relying on the cluster-name fallback.
        if cluster_name.starts_with("xdstp:") {
            return Err(Error::Validation(
                "CDS's EDS service name is not set with a new-style cluster name".into(),
            ));
        }
        cluster_name.to_string()
    } else {
        raw_eds_service_name.to_string()
    };

    Ok(ClusterDiscovery::Eds {
        eds_service_name,
        raw_eds_service_name: raw_eds_service_name.to_string(),
    })
}

fn validate_logical_dns_discovery(message: &Cluster) -> xds_client::Result<ClusterDiscovery> {
    if !message.has_load_assignment() {
        return Err(Error::Validation(
            "load_assignment not present for LOGICAL_DNS cluster".into(),
        ));
    }
    let load_assignment = message.load_assignment();

    let localities = load_assignment.endpoints();
    if localities.len() != 1 {
        return Err(Error::Validation(format!(
            "load_assignment for LOGICAL_DNS cluster must have exactly one locality, got {}",
            localities.len()
        )));
    }
    let lb_endpoints = localities.get(0).expect("checked len == 1").lb_endpoints();
    if lb_endpoints.len() != 1 {
        return Err(Error::Validation(format!(
            "locality for LOGICAL_DNS cluster must have exactly one endpoint, got {}",
            lb_endpoints.len()
        )));
    }
    let lb_endpoint = lb_endpoints.get(0).expect("checked len == 1");

    if !lb_endpoint.has_endpoint() {
        return Err(Error::Validation(
            "endpoint for LOGICAL_DNS cluster not set".into(),
        ));
    }
    let endpoint = lb_endpoint.endpoint();

    if !endpoint.has_address() {
        return Err(Error::Validation(
            "socket address for endpoint for LOGICAL_DNS cluster not set".into(),
        ));
    }
    let address = endpoint.address();
    if !address.has_socket_address() {
        return Err(Error::Validation(
            "socket address for endpoint for LOGICAL_DNS cluster not set".into(),
        ));
    }
    let socket_address = address.socket_address();

    let resolver_name = socket_address.resolver_name();
    if !resolver_name.is_empty() {
        return Err(Error::Validation(format!(
            "socket address for endpoint for LOGICAL_DNS cluster has unexpected custom resolver name: {resolver_name}"
        )));
    }

    let hostname = socket_address.address().to_str().unwrap_or_default();
    if hostname.is_empty() {
        return Err(Error::Validation(
            "host for endpoint for LOGICAL_DNS cluster not set".into(),
        ));
    }
    let port = socket_address.port_value();
    if port == 0 {
        return Err(Error::Validation(
            "port for endpoint for LOGICAL_DNS cluster not set".into(),
        ));
    }
    let port = u16::try_from(port).map_err(|_| {
        Error::Validation(format!(
            "port for endpoint for LOGICAL_DNS cluster is out of range: {port}"
        ))
    })?;

    Ok(ClusterDiscovery::LogicalDns {
        hostname: hostname.to_string(),
        port,
    })
}

fn validate_aggregate_discovery(
    custom: crate::generated::envoy_config_cluster_v3_cluster_proto::cluster::CustomClusterTypeView<
        '_,
    >,
) -> xds_client::Result<ClusterDiscovery> {
    if !custom.has_typed_config() {
        return Err(Error::Validation(
            "aggregate cluster missing typed_config".into(),
        ));
    }
    let any = custom.typed_config();
    let type_url = any.type_url().to_str().unwrap_or_default();
    if type_url != AGGREGATE_CLUSTER_CONFIG_TYPE_URL {
        return Err(Error::Validation(format!(
            "unexpected aggregate cluster typed_config type_url: '{type_url}'"
        )));
    }
    let cluster_config = AggregateClusterConfig::parse(any.value()).map_err(|e| {
        Error::Validation(format!("failed to unmarshal aggregate cluster config: {e}"))
    })?;

    let children: Vec<String> = cluster_config
        .clusters()
        .into_iter()
        .map(|c| c.to_str().unwrap_or_default().to_string())
        .collect();
    if children.is_empty() {
        return Err(Error::Validation(
            "aggregate cluster has empty clusters field in response".into(),
        ));
    }

    Ok(ClusterDiscovery::Aggregate { children })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generated::envoy_config_cluster_v3_cluster_proto::cluster::CustomClusterType;
    use crate::generated::envoy_config_cluster_v3_cluster_proto::cluster::EdsClusterConfig;
    use crate::generated::envoy_config_core_v3_address_proto::Address;
    use crate::generated::envoy_config_core_v3_address_proto::SocketAddress;
    use crate::generated::envoy_config_core_v3_config_source_proto::AggregatedConfigSource;
    use crate::generated::envoy_config_core_v3_config_source_proto::ConfigSource;
    use crate::generated::envoy_config_endpoint_v3_endpoint_components_proto::Endpoint;
    use crate::generated::envoy_config_endpoint_v3_endpoint_components_proto::LbEndpoint;
    use crate::generated::envoy_config_endpoint_v3_endpoint_components_proto::LocalityLbEndpoints;
    use crate::generated::envoy_config_endpoint_v3_endpoint_proto::ClusterLoadAssignment;
    use protobuf::Serialize;
    use protobuf_well_known_types::Any;

    fn make_ads_eds_config() -> EdsClusterConfig {
        let mut eds_cfg = EdsClusterConfig::new();
        let mut config_source = ConfigSource::new();
        config_source.set_ads(AggregatedConfigSource::new());
        eds_cfg.set_eds_config(config_source);
        eds_cfg
    }

    fn make_cluster(name: &str) -> Cluster {
        let mut cluster = Cluster::new();
        cluster.set_name(name);
        cluster.set_type(DiscoveryType::Eds);
        cluster.set_eds_cluster_config(make_ads_eds_config());
        cluster
    }

    fn make_logical_dns_cluster(host: &str, port: u32) -> Cluster {
        let mut cluster = Cluster::new();
        cluster.set_name("dns-cluster");
        cluster.set_type(DiscoveryType::LogicalDns);

        let mut socket_address = SocketAddress::new();
        socket_address.set_address(host);
        socket_address.set_port_value(port);
        let mut address = Address::new();
        address.set_socket_address(socket_address);
        let mut endpoint = Endpoint::new();
        endpoint.set_address(address);
        let mut lb_endpoint = LbEndpoint::new();
        lb_endpoint.set_endpoint(endpoint);
        let mut locality_lb_endpoints = LocalityLbEndpoints::new();
        locality_lb_endpoints.lb_endpoints_mut().push(lb_endpoint);
        let mut cla = ClusterLoadAssignment::new();
        cla.endpoints_mut().push(locality_lb_endpoints);
        cluster.set_load_assignment(cla);
        cluster
    }

    #[test]
    fn validate_eds_basic() {
        let cluster = make_cluster("my-cluster");
        let validated = ClusterResource::validate(cluster).expect("should validate");
        assert_eq!(validated.name, "my-cluster");
        match validated.discovery {
            ClusterDiscovery::Eds {
                eds_service_name,
                raw_eds_service_name,
            } => {
                assert_eq!(eds_service_name, "my-cluster");
                assert_eq!(raw_eds_service_name, "");
            }
            other => panic!("expected Eds, got {other:?}"),
        }
    }

    #[test]
    fn validate_eds_service_name_override() {
        let mut cluster = make_cluster("my-cluster");
        let mut eds_cfg = make_ads_eds_config();
        eds_cfg.set_service_name("eds-svc");
        cluster.set_eds_cluster_config(eds_cfg);
        let validated = ClusterResource::validate(cluster).unwrap();
        match validated.discovery {
            ClusterDiscovery::Eds {
                eds_service_name,
                raw_eds_service_name,
            } => {
                assert_eq!(eds_service_name, "eds-svc");
                assert_eq!(raw_eds_service_name, "eds-svc");
            }
            other => panic!("expected Eds, got {other:?}"),
        }
    }

    #[test]
    fn validate_eds_rejects_missing_eds_config() {
        let mut cluster = Cluster::new();
        cluster.set_name("my-cluster");
        cluster.set_type(DiscoveryType::Eds);
        let err = ClusterResource::validate(cluster).unwrap_err();
        assert!(err.to_string().contains("EDS config source is not set"));
    }

    #[test]
    fn validate_eds_xdstp_name_requires_service_name() {
        let cluster = make_cluster("xdstp://example.com/envoy.config.cluster.v3.Cluster/foo");
        let err = ClusterResource::validate(cluster).unwrap_err();
        assert!(err.to_string().contains("new-style cluster name"));
    }

    #[test]
    fn validate_eds_rejects_non_ads_non_self_config_source() {
        let mut cluster = make_cluster("my-cluster");
        let mut eds_cfg = EdsClusterConfig::new();
        let mut config_source = ConfigSource::new();
        config_source.set_path("/some/path");
        eds_cfg.set_eds_config(config_source);
        cluster.set_eds_cluster_config(eds_cfg);
        let err = ClusterResource::validate(cluster).unwrap_err();
        assert!(err.to_string().contains("not ADS or Self"));
    }

    #[test]
    fn validate_eds_accepts_ads_config_source() {
        let mut cluster = make_cluster("my-cluster");
        let mut eds_cfg = EdsClusterConfig::new();
        let mut config_source = ConfigSource::new();
        config_source.set_ads(AggregatedConfigSource::new());
        eds_cfg.set_eds_config(config_source);
        cluster.set_eds_cluster_config(eds_cfg);
        assert!(ClusterResource::validate(cluster).is_ok());
    }

    #[test]
    fn validate_logical_dns() {
        let cluster = make_logical_dns_cluster("example.com", 443);
        let validated = ClusterResource::validate(cluster).expect("should validate");
        match validated.discovery {
            ClusterDiscovery::LogicalDns { hostname, port } => {
                assert_eq!(hostname, "example.com");
                assert_eq!(port, 443);
            }
            other => panic!("expected LogicalDns, got {other:?}"),
        }
    }

    #[test]
    fn validate_logical_dns_rejects_out_of_range_port() {
        // 65536 must be rejected outright rather than truncated to 0.
        let cluster = make_logical_dns_cluster("example.com", 65_536);
        let err = ClusterResource::validate(cluster).unwrap_err();
        assert!(err.to_string().contains("out of range"));
    }

    #[test]
    fn validate_logical_dns_missing_load_assignment() {
        let mut cluster = Cluster::new();
        cluster.set_name("dns-cluster");
        cluster.set_type(DiscoveryType::LogicalDns);
        let err = ClusterResource::validate(cluster).unwrap_err();
        assert!(err.to_string().contains("load_assignment not present"));
    }

    #[test]
    fn validate_aggregate() {
        let mut inner = AggregateClusterConfig::new();
        inner.clusters_mut().push("child-a");
        inner.clusters_mut().push("child-b");

        let mut any = Any::new();
        any.set_type_url(
            "type.googleapis.com/envoy.extensions.clusters.aggregate.v3.ClusterConfig",
        );
        any.set_value(inner.serialize().expect("serialize"));

        let mut custom = CustomClusterType::new();
        custom.set_name("envoy.clusters.aggregate");
        custom.set_typed_config(any);

        let mut cluster = Cluster::new();
        cluster.set_name("aggregate-cluster");
        cluster.set_cluster_type(custom);

        let validated = ClusterResource::validate(cluster).expect("should validate");
        match validated.discovery {
            ClusterDiscovery::Aggregate { children } => {
                assert_eq!(children, vec!["child-a".to_string(), "child-b".to_string()]);
            }
            other => panic!("expected Aggregate, got {other:?}"),
        }
    }

    #[test]
    fn validate_aggregate_rejects_unexpected_typed_config_type_url() {
        let mut inner = AggregateClusterConfig::new();
        inner.clusters_mut().push("child-a");

        let mut any = Any::new();
        any.set_type_url("type.googleapis.com/envoy.config.cluster.v3.Cluster");
        any.set_value(inner.serialize().expect("serialize"));

        let mut custom = CustomClusterType::new();
        custom.set_name("envoy.clusters.aggregate");
        custom.set_typed_config(any);

        let mut cluster = Cluster::new();
        cluster.set_name("aggregate-cluster");
        cluster.set_cluster_type(custom);

        let err = ClusterResource::validate(cluster).unwrap_err();
        assert!(err.to_string().contains("type_url"));
    }

    #[test]
    fn validate_aggregate_rejects_empty_children() {
        let inner = AggregateClusterConfig::new();
        let mut any = Any::new();
        any.set_type_url(
            "type.googleapis.com/envoy.extensions.clusters.aggregate.v3.ClusterConfig",
        );
        any.set_value(inner.serialize().expect("serialize"));

        let mut custom = CustomClusterType::new();
        custom.set_name("envoy.clusters.aggregate");
        custom.set_typed_config(any);

        let mut cluster = Cluster::new();
        cluster.set_name("aggregate-cluster");
        cluster.set_cluster_type(custom);

        let err = ClusterResource::validate(cluster).unwrap_err();
        assert!(err.to_string().contains("empty clusters field"));
    }

    #[test]
    fn validate_empty_name() {
        let cluster = make_cluster("");
        let err = ClusterResource::validate(cluster).unwrap_err();
        assert!(err.to_string().contains("cluster name is empty"));
    }

    #[test]
    fn validate_unsupported_discovery_type_rejected() {
        let mut cluster = Cluster::new();
        cluster.set_name("static-cluster");
        cluster.set_type(DiscoveryType::Static);
        let err = ClusterResource::validate(cluster).unwrap_err();
        assert!(
            err.to_string()
                .contains("unsupported cluster discovery type")
        );
    }

    #[test]
    fn deserialize_roundtrip() {
        let cluster = make_cluster("test");
        let bytes = cluster.serialize().expect("serialize");
        let deserialized = ClusterResource::deserialize(bytes::Bytes::from(bytes)).unwrap();
        assert_eq!(ClusterResource::name(&deserialized), "test");
    }

    #[test]
    fn validate_circuit_breakers_default_when_absent() {
        let cluster = make_cluster("my-cluster");
        let validated = ClusterResource::validate(cluster).unwrap();
        assert_eq!(
            validated.max_concurrent_requests,
            DEFAULT_MAX_CONCURRENT_REQUESTS
        );
    }

    #[test]
    fn validate_circuit_breakers_custom_max_requests() {
        use crate::generated::envoy_config_cluster_v3_circuit_breaker_proto::CircuitBreakers;
        use crate::generated::envoy_config_cluster_v3_circuit_breaker_proto::circuit_breakers::Thresholds;
        use protobuf_well_known_types::UInt32Value;

        let mut max_req = UInt32Value::new();
        max_req.set_value(256);

        let mut default_thresh = Thresholds::new();
        default_thresh.set_priority(RoutingPriority::Default);
        default_thresh.set_max_requests(max_req);

        let mut second_default = Thresholds::new();
        second_default.set_priority(RoutingPriority::Default);
        let mut second_max = UInt32Value::new();
        second_max.set_value(999);
        second_default.set_max_requests(second_max);

        let mut cb = CircuitBreakers::new();
        cb.thresholds_mut().push(default_thresh);
        cb.thresholds_mut().push(second_default);

        let mut cluster = make_cluster("my-cluster");
        cluster.set_circuit_breakers(cb);

        let validated = ClusterResource::validate(cluster).unwrap();
        // Per gRFC A32, the first DEFAULT threshold entry wins.
        assert_eq!(validated.max_concurrent_requests, 256);
    }

    #[test]
    fn validate_circuit_breakers_ignores_non_default_priority_and_unset_max_requests() {
        use crate::generated::envoy_config_cluster_v3_circuit_breaker_proto::CircuitBreakers;
        use crate::generated::envoy_config_cluster_v3_circuit_breaker_proto::circuit_breakers::Thresholds;
        use protobuf_well_known_types::UInt32Value;

        let mut high_thresh = Thresholds::new();
        high_thresh.set_priority(RoutingPriority::High);
        let mut high_max = UInt32Value::new();
        high_max.set_value(42);
        high_thresh.set_max_requests(high_max);

        // DEFAULT priority present, but max_requests is unset.
        let mut default_unset = Thresholds::new();
        default_unset.set_priority(RoutingPriority::Default);

        let mut cb = CircuitBreakers::new();
        cb.thresholds_mut().push(high_thresh);
        cb.thresholds_mut().push(default_unset);

        let mut cluster = make_cluster("my-cluster");
        cluster.set_circuit_breakers(cb);

        let validated = ClusterResource::validate(cluster).unwrap();
        assert_eq!(
            validated.max_concurrent_requests,
            DEFAULT_MAX_CONCURRENT_REQUESTS
        );
    }

    fn make_lb_policy_entry(
        any: Any,
    ) -> crate::generated::envoy_config_cluster_v3_cluster_proto::load_balancing_policy::Policy
    {
        use crate::generated::envoy_config_cluster_v3_cluster_proto::load_balancing_policy::Policy;
        use crate::generated::envoy_config_core_v3_extension_proto::TypedExtensionConfig;

        let mut ext = TypedExtensionConfig::new();
        ext.set_name("ext");
        ext.set_typed_config(any);
        let mut policy = Policy::new();
        policy.set_typed_extension_config(ext);
        policy
    }

    fn pack_any_msg<M: protobuf::Message>(type_url: &str, msg: &M) -> Any {
        let mut any = Any::new();
        any.set_type_url(type_url);
        any.set_value(msg.serialize().expect("serialize"));
        any
    }

    #[test]
    fn validate_default_lb_policy_config_is_wrr_locality_round_robin() {
        let cluster = make_cluster("my-cluster");
        let validated = ClusterResource::validate(cluster).expect("should validate");
        assert_eq!(
            validated.lb_policy_config,
            vec![json!({
                "xds_wrr_locality_experimental": {
                    "childPolicy": [{ "round_robin": {} }]
                }
            })]
        );
    }

    #[test]
    fn validate_legacy_least_request_lb_policy() {
        use crate::generated::envoy_config_cluster_v3_cluster_proto::cluster::LeastRequestLbConfig;
        use protobuf_well_known_types::UInt32Value;

        // Without lb_config -> empty least_request config wrapped in wrr_locality.
        let mut cluster = make_cluster("lr-default");
        cluster.set_lb_policy(LbPolicy::LeastRequest);
        let validated = ClusterResource::validate(cluster).expect("should validate");
        assert_eq!(
            validated.lb_policy_config,
            vec![json!({
                "xds_wrr_locality_experimental": {
                    "childPolicy": [{ "least_request_experimental": {} }]
                }
            })]
        );

        // With valid choice_count (including > 10 which least_request_experimental caps to 10).
        for count in [2, 5, 15] {
            let mut cluster = make_cluster("lr-custom");
            cluster.set_lb_policy(LbPolicy::LeastRequest);
            let mut lr_cfg = LeastRequestLbConfig::new();
            let mut cc = UInt32Value::new();
            cc.set_value(count);
            lr_cfg.set_choice_count(cc);
            cluster.set_least_request_lb_config(lr_cfg);

            let validated = ClusterResource::validate(cluster).expect("should validate");
            assert_eq!(
                validated.lb_policy_config,
                vec![json!({
                    "xds_wrr_locality_experimental": {
                        "childPolicy": [{
                            "least_request_experimental": { "choiceCount": count }
                        }]
                    }
                })]
            );
        }

        // choice_count < 2 (0 and 1) must be rejected.
        for invalid in [0, 1] {
            let mut cluster = make_cluster("lr-invalid");
            cluster.set_lb_policy(LbPolicy::LeastRequest);
            let mut lr_cfg = LeastRequestLbConfig::new();
            let mut cc = UInt32Value::new();
            cc.set_value(invalid);
            lr_cfg.set_choice_count(cc);
            cluster.set_least_request_lb_config(lr_cfg);

            let err = ClusterResource::validate(cluster).unwrap_err();
            assert!(err.to_string().contains("at least 2"), "got: {err}");
        }
    }

    #[test]
    fn validate_legacy_unsupported_lb_policies_rejected() {
        for unsupported in [
            LbPolicy::RingHash,
            LbPolicy::Random,
            LbPolicy::Maglev,
            LbPolicy::ClusterProvided,
            LbPolicy::LoadBalancingPolicyConfig,
        ] {
            let mut cluster = make_cluster("unsupported-lb");
            cluster.set_lb_policy(unsupported);
            let err = ClusterResource::validate(cluster).unwrap_err();
            assert!(
                err.to_string().contains("unsupported cluster lb_policy"),
                "policy={unsupported:?}, got: {err}"
            );
        }
    }

    #[test]
    fn validate_load_balancing_policy_overrides_legacy_fields() {
        use crate::generated::envoy_config_cluster_v3_cluster_proto::LoadBalancingPolicy;
        use crate::generated::envoy_config_cluster_v3_cluster_proto::cluster::LeastRequestLbConfig;
        use crate::generated::envoy_extensions_load_balancing_policies_round_robin_v3_round_robin_proto::RoundRobin;
        use protobuf_well_known_types::UInt32Value;

        let rr_lbp = || {
            let mut lbp = LoadBalancingPolicy::new();
            lbp.policies_mut().push(make_lb_policy_entry(pack_any_msg(
                "type.googleapis.com/envoy.extensions.load_balancing_policies.round_robin.v3.RoundRobin",
                &RoundRobin::new(),
            )));
            lbp
        };

        // Even when legacy lb_policy is LOAD_BALANCING_POLICY_CONFIG or RANDOM,
        // load_balancing_policy takes precedence.
        for legacy in [
            LbPolicy::LoadBalancingPolicyConfig,
            LbPolicy::Random,
            LbPolicy::RingHash,
        ] {
            let mut cluster = make_cluster("a52-override");
            cluster.set_lb_policy(legacy);
            cluster.set_load_balancing_policy(rr_lbp());
            let validated = ClusterResource::validate(cluster).expect("should validate");
            assert_eq!(
                validated.lb_policy_config,
                vec![json!({ "round_robin": {} })]
            );
        }

        // Invalid legacy lb_config is ignored when load_balancing_policy is set.
        let mut cluster = make_cluster("a52-ignore-legacy-config");
        cluster.set_lb_policy(LbPolicy::LeastRequest);
        let mut bad_lr = LeastRequestLbConfig::new();
        let mut cc = UInt32Value::new();
        cc.set_value(1);
        bad_lr.set_choice_count(cc);
        cluster.set_least_request_lb_config(bad_lr);
        cluster.set_load_balancing_policy(rr_lbp());
        let validated = ClusterResource::validate(cluster).expect("should ignore legacy lb_config");
        assert_eq!(
            validated.lb_policy_config,
            vec![json!({ "round_robin": {} })]
        );

        // Present but empty load_balancing_policy must NACK rather than falling
        // back to legacy lb_policy.
        let mut cluster = make_cluster("a52-empty");
        cluster.set_lb_policy(LbPolicy::RoundRobin);
        cluster.set_load_balancing_policy(LoadBalancingPolicy::new());
        let err = ClusterResource::validate(cluster).unwrap_err();
        assert!(
            err.to_string()
                .contains("no supported load balancing policy"),
            "got: {err}"
        );
    }

    #[test]
    fn validate_load_balancing_policy_parses_custom_config_with_grpc_lb_registry() {
        use grpc::__unstable::client::load_balancing::ChannelController;
        use grpc::__unstable::client::load_balancing::GLOBAL_LB_REGISTRY;
        use grpc::__unstable::client::load_balancing::LbConfigJson;
        use grpc::__unstable::client::load_balancing::LbPolicy as GrpcLbPolicy;
        use grpc::__unstable::client::load_balancing::LbPolicyBuilder;
        use grpc::__unstable::client::load_balancing::LbPolicyOptions;
        use grpc::__unstable::client::load_balancing::WorkData;
        use grpc::__unstable::client::name_resolution::ResolverUpdate;
        use protobuf_well_known_types::Struct;
        use protobuf_well_known_types::Value as ProtoValue;
        use serde::Deserialize;

        use crate::generated::envoy_config_cluster_v3_cluster_proto::LoadBalancingPolicy;
        use crate::generated::envoy_extensions_load_balancing_policies_round_robin_v3_round_robin_proto::RoundRobin;
        use crate::generated::envoy_extensions_load_balancing_policies_wrr_locality_v3_wrr_locality_proto::WrrLocality;
        use crate::generated::xds_type_v3_typed_struct_proto::TypedStruct;

        const CUSTOM_NAME: &str = "test.a52.ClusterValidatedCustomLb";

        #[derive(Debug, Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct StrictCustomConfig {
            choice_count: u32,
        }

        #[derive(Debug)]
        struct StrictCustomPolicy;

        impl GrpcLbPolicy for StrictCustomPolicy {
            type LbConfig = StrictCustomConfig;

            fn resolver_update(
                &mut self,
                _update: ResolverUpdate,
                _config: &Self::LbConfig,
                _channel_controller: &mut dyn ChannelController,
            ) -> Result<(), String> {
                Ok(())
            }

            fn work(
                &mut self,
                _data: Option<WorkData>,
                _channel_controller: &mut dyn ChannelController,
            ) {
            }

            fn exit_idle(&mut self, _channel_controller: &mut dyn ChannelController) {}
        }

        #[derive(Debug)]
        struct StrictCustomBuilder;

        impl LbPolicyBuilder for StrictCustomBuilder {
            type LbPolicy = StrictCustomPolicy;

            fn build(&self, _options: LbPolicyOptions) -> Self::LbPolicy {
                StrictCustomPolicy
            }

            fn name(&self) -> &'static str {
                CUSTOM_NAME
            }

            fn parse_config(&self, config: &LbConfigJson) -> Result<StrictCustomConfig, String> {
                let parsed: StrictCustomConfig = config
                    .convert_to()
                    .map_err(|e| format!("invalid custom config: {e}"))?;
                if parsed.choice_count < 2 {
                    return Err("custom choiceCount must be >= 2".into());
                }
                Ok(parsed)
            }
        }

        GLOBAL_LB_REGISTRY.add_builder(StrictCustomBuilder);

        let make_custom_entry = |choice_count: Option<ProtoValue>| {
            let mut s = Struct::new();
            if let Some(val) = choice_count {
                s.fields_mut().insert("choiceCount", val);
            }
            let mut ts = TypedStruct::new();
            ts.set_type_url(format!("type.googleapis.com/{CUSTOM_NAME}"));
            ts.set_value(s);
            make_lb_policy_entry(pack_any_msg(
                "type.googleapis.com/xds.type.v3.TypedStruct",
                &ts,
            ))
        };

        let rr_entry = || {
            make_lb_policy_entry(pack_any_msg(
                "type.googleapis.com/envoy.extensions.load_balancing_policies.round_robin.v3.RoundRobin",
                &RoundRobin::new(),
            ))
        };

        // Valid custom policy inside WrrLocality -> accepted.
        let mut valid_val = ProtoValue::new();
        valid_val.set_number_value(5.0);
        let mut inner_lbp = LoadBalancingPolicy::new();
        inner_lbp
            .policies_mut()
            .push(make_custom_entry(Some(valid_val)));
        inner_lbp.policies_mut().push(rr_entry());
        let mut wrr = WrrLocality::new();
        wrr.set_endpoint_picking_policy(inner_lbp);
        let mut outer_lbp = LoadBalancingPolicy::new();
        outer_lbp.policies_mut().push(make_lb_policy_entry(pack_any_msg(
            "type.googleapis.com/envoy.extensions.load_balancing_policies.wrr_locality.v3.WrrLocality",
            &wrr,
        )));

        let mut cluster = make_cluster("custom-valid");
        cluster.set_load_balancing_policy(outer_lbp);
        let validated = ClusterResource::validate(cluster).expect("valid custom LB should pass");
        assert_eq!(
            validated.lb_policy_config,
            vec![json!({
                "xds_wrr_locality_experimental": {
                    "childPolicy": [{
                        CUSTOM_NAME: { "choiceCount": 5 }
                    }]
                }
            })]
        );

        // Invalid custom policy config (choiceCount = 1) fails gRPC LB policy
        // registry parsing and NACKs even though RoundRobin follows it.
        let mut bad_num = ProtoValue::new();
        bad_num.set_number_value(1.0);
        let mut bad_lbp = LoadBalancingPolicy::new();
        bad_lbp
            .policies_mut()
            .push(make_custom_entry(Some(bad_num)));
        bad_lbp.policies_mut().push(rr_entry());

        let mut cluster = make_cluster("custom-bad-value");
        cluster.set_load_balancing_policy(bad_lbp);
        let err = ClusterResource::validate(cluster).unwrap_err();
        assert!(
            err.to_string().contains("custom choiceCount must be >= 2"),
            "got: {err}"
        );

        // Wrong field type in custom policy nested inside WrrLocality also NACKs.
        let mut wrong_type = ProtoValue::new();
        wrong_type.set_string_value("not_a_number");
        let mut bad_inner = LoadBalancingPolicy::new();
        bad_inner
            .policies_mut()
            .push(make_custom_entry(Some(wrong_type)));
        let mut wrr_bad = WrrLocality::new();
        wrr_bad.set_endpoint_picking_policy(bad_inner);
        let mut outer_bad = LoadBalancingPolicy::new();
        outer_bad.policies_mut().push(make_lb_policy_entry(pack_any_msg(
            "type.googleapis.com/envoy.extensions.load_balancing_policies.wrr_locality.v3.WrrLocality",
            &wrr_bad,
        )));

        let mut cluster = make_cluster("custom-wrong-type-nested");
        cluster.set_load_balancing_policy(outer_bad);
        let err = ClusterResource::validate(cluster).unwrap_err();
        assert!(
            err.to_string().contains("invalid cluster lb_policy_config"),
            "got: {err}"
        );
    }

    #[test]
    fn validate_load_balancing_policy_recursion_limit_nacks() {
        use crate::generated::envoy_config_cluster_v3_cluster_proto::LoadBalancingPolicy;
        use crate::generated::envoy_extensions_load_balancing_policies_round_robin_v3_round_robin_proto::RoundRobin;
        use crate::generated::envoy_extensions_load_balancing_policies_wrr_locality_v3_wrr_locality_proto::WrrLocality;

        let mut lbp = LoadBalancingPolicy::new();
        lbp.policies_mut().push(make_lb_policy_entry(pack_any_msg(
            "type.googleapis.com/envoy.extensions.load_balancing_policies.round_robin.v3.RoundRobin",
            &RoundRobin::new(),
        )));
        for _ in 0..16 {
            let mut wrr = WrrLocality::new();
            wrr.set_endpoint_picking_policy(lbp);
            let mut outer = LoadBalancingPolicy::new();
            outer.policies_mut().push(make_lb_policy_entry(pack_any_msg(
                "type.googleapis.com/envoy.extensions.load_balancing_policies.wrr_locality.v3.WrrLocality",
                &wrr,
            )));
            lbp = outer;
        }

        let mut cluster = make_cluster("too-deep");
        cluster.set_load_balancing_policy(lbp);
        let err = ClusterResource::validate(cluster).unwrap_err();
        assert!(
            err.to_string()
                .contains("exceeded max recursion depth of 16"),
            "got: {err}"
        );
    }

    #[test]
    fn validate_aggregate_cluster_with_load_balancing_policy() {
        use crate::generated::envoy_config_cluster_v3_cluster_proto::LoadBalancingPolicy;
        use crate::generated::envoy_extensions_load_balancing_policies_least_request_v3_least_request_proto::LeastRequest;
        use crate::generated::envoy_extensions_load_balancing_policies_wrr_locality_v3_wrr_locality_proto::WrrLocality;
        use protobuf_well_known_types::UInt32Value;

        let mut inner = AggregateClusterConfig::new();
        inner.clusters_mut().push("leaf-a");

        let mut custom = CustomClusterType::new();
        custom.set_name("envoy.clusters.aggregate");
        custom.set_typed_config(pack_any_msg(
            "type.googleapis.com/envoy.extensions.clusters.aggregate.v3.ClusterConfig",
            &inner,
        ));

        let mut lr = LeastRequest::new();
        let mut cc = UInt32Value::new();
        cc.set_value(3);
        lr.set_choice_count(cc);
        let mut inner_lbp = LoadBalancingPolicy::new();
        inner_lbp.policies_mut().push(make_lb_policy_entry(pack_any_msg(
            "type.googleapis.com/envoy.extensions.load_balancing_policies.least_request.v3.LeastRequest",
            &lr,
        )));
        let mut wrr = WrrLocality::new();
        wrr.set_endpoint_picking_policy(inner_lbp);
        let mut lbp = LoadBalancingPolicy::new();
        lbp.policies_mut().push(make_lb_policy_entry(pack_any_msg(
            "type.googleapis.com/envoy.extensions.load_balancing_policies.wrr_locality.v3.WrrLocality",
            &wrr,
        )));

        let mut cluster = Cluster::new();
        cluster.set_name("agg-cluster");
        cluster.set_cluster_type(custom);
        cluster.set_load_balancing_policy(lbp);

        let validated = ClusterResource::validate(cluster).expect("should validate");
        assert_eq!(
            validated.lb_policy_config,
            vec![json!({
                "xds_wrr_locality_experimental": {
                    "childPolicy": [{
                        "least_request_experimental": { "choiceCount": 3 }
                    }]
                }
            })]
        );
    }

    #[test]
    fn validate_cluster_wrr_locality_custom_policy_runs_end_to_end() {
        use std::sync::Arc;
        use std::sync::Mutex;

        use grpc::__unstable::client::load_balancing::ChannelController;
        use grpc::__unstable::client::load_balancing::GLOBAL_LB_REGISTRY;
        use grpc::__unstable::client::load_balancing::LbConfigJson;
        use grpc::__unstable::client::load_balancing::LbPolicy as GrpcLbPolicy;
        use grpc::__unstable::client::load_balancing::LbPolicyBuilder;
        use grpc::__unstable::client::load_balancing::LbPolicyOptions;
        use grpc::__unstable::client::load_balancing::LbState;
        use grpc::__unstable::client::load_balancing::WorkData;
        use grpc::__unstable::client::load_balancing::endpoint_filtering::set_path_in_endpoint;
        use grpc::__unstable::client::load_balancing::test_utils::TestEnv;
        use grpc::__unstable::client::load_balancing::test_utils::register_default_policies;
        use grpc::__unstable::client::name_resolution::Endpoint as GrpcEndpoint;
        use grpc::__unstable::client::name_resolution::ResolverUpdate;
        use grpc::core::Address as GrpcAddress;
        use grpc::rt::test_runtime;
        use protobuf_well_known_types::Struct;
        use protobuf_well_known_types::Value as ProtoValue;
        use serde::Deserialize;

        use crate::generated::envoy_config_cluster_v3_cluster_proto::LoadBalancingPolicy;
        use crate::generated::envoy_extensions_load_balancing_policies_wrr_locality_v3_wrr_locality_proto::WrrLocality;
        use crate::generated::xds_type_v3_typed_struct_proto::TypedStruct;
        use crate::load_balancing::wrr_locality::set_locality_weight;
        use crate::resource::Locality;

        const E2E_POLICY_NAME: &str = "test.a52.EndToEndCustomLb";

        #[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
        struct E2eConfig {
            tag: String,
            count: u32,
        }

        #[derive(Debug)]
        struct E2ePolicy {
            seen: Arc<Mutex<Vec<E2eConfig>>>,
        }

        impl GrpcLbPolicy for E2ePolicy {
            type LbConfig = E2eConfig;

            fn resolver_update(
                &mut self,
                _update: ResolverUpdate,
                config: &Self::LbConfig,
                channel_controller: &mut dyn ChannelController,
            ) -> Result<(), String> {
                self.seen.lock().unwrap().push(config.clone());
                channel_controller.update_picker(LbState::initial());
                Ok(())
            }

            fn work(
                &mut self,
                _data: Option<WorkData>,
                _channel_controller: &mut dyn ChannelController,
            ) {
            }

            fn exit_idle(&mut self, _channel_controller: &mut dyn ChannelController) {}
        }

        #[derive(Debug)]
        struct E2eBuilder {
            seen: Arc<Mutex<Vec<E2eConfig>>>,
        }

        impl LbPolicyBuilder for E2eBuilder {
            type LbPolicy = E2ePolicy;

            fn build(&self, _options: LbPolicyOptions) -> Self::LbPolicy {
                E2ePolicy {
                    seen: Arc::clone(&self.seen),
                }
            }

            fn name(&self) -> &'static str {
                E2E_POLICY_NAME
            }

            fn parse_config(&self, config: &LbConfigJson) -> Result<E2eConfig, String> {
                config.convert_to().map_err(|e| e.to_string())
            }
        }

        let seen = Arc::new(Mutex::new(Vec::new()));
        GLOBAL_LB_REGISTRY.add_builder(E2eBuilder {
            seen: Arc::clone(&seen),
        });

        let mut s = Struct::new();
        let mut tag_val = ProtoValue::new();
        tag_val.set_string_value("from-cds");
        s.fields_mut().insert("tag", tag_val);
        let mut count_val = ProtoValue::new();
        count_val.set_number_value(3.0);
        s.fields_mut().insert("count", count_val);

        let mut ts = TypedStruct::new();
        ts.set_type_url(format!("type.googleapis.com/{E2E_POLICY_NAME}"));
        ts.set_value(s);

        let mut inner_lbp = LoadBalancingPolicy::new();
        inner_lbp
            .policies_mut()
            .push(make_lb_policy_entry(pack_any_msg(
                "type.googleapis.com/xds.type.v3.TypedStruct",
                &ts,
            )));
        let mut wrr = WrrLocality::new();
        wrr.set_endpoint_picking_policy(inner_lbp);
        let mut outer_lbp = LoadBalancingPolicy::new();
        outer_lbp.policies_mut().push(make_lb_policy_entry(pack_any_msg(
            "type.googleapis.com/envoy.extensions.load_balancing_policies.wrr_locality.v3.WrrLocality",
            &wrr,
        )));

        let mut cluster = make_cluster("e2e-custom-cluster");
        cluster.set_load_balancing_policy(outer_lbp);
        let validated = ClusterResource::validate(cluster).expect("cluster should validate");

        // Parse the validated lb_policy_config and drive the resulting
        // `xds_wrr_locality_experimental` policy with a weighted locality endpoint.
        let parsed: ParsedLbConfig =
            serde_json::from_value(Value::Array(validated.lb_policy_config))
                .expect("validated lb_policy_config must parse");
        assert_eq!(parsed.builder.name(), WRR_LOCALITY_POLICY_NAME);

        // Register default channel LB policies (including
        // `weighted_target_experimental`, which `xds_wrr_locality_experimental`
        // delegates to) since this test drives the policy without a `Channel`.
        register_default_policies();

        let mut env = TestEnv::new(|work_scheduler| {
            parsed.builder.build(LbPolicyOptions {
                work_scheduler,
                runtime: test_runtime(),
            })
        });

        let locality = Locality {
            region: "r1".to_string(),
            zone: "z1".to_string(),
            sub_zone: "sz1".to_string(),
        };
        let mut addr = GrpcAddress::default();
        addr.address = "10.0.0.1:8080".to_string().into();
        let mut ep = GrpcEndpoint::default();
        ep.addresses = vec![addr];
        ep.attributes = ep.attributes.add(locality.clone());
        let ep = set_locality_weight(ep, 10);
        let ep = set_path_in_endpoint(ep, vec![locality.to_string()]);

        let mut update = ResolverUpdate::default();
        update.endpoints = Ok(vec![ep]);
        env.policy
            .resolver_update(update, &parsed.config, &mut env.tcc)
            .expect("wrr_locality resolver_update should succeed");

        assert_eq!(
            *seen.lock().unwrap(),
            vec![E2eConfig {
                tag: "from-cds".to_string(),
                count: 3,
            }]
        );
    }
}
