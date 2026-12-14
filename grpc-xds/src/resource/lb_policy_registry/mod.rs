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

//! xDS Load Balancing Policy Registry ([gRFC A52]).
//!
//! Converts an xDS `envoy.config.cluster.v3.LoadBalancingPolicy` proto into a
//! gRPC `LoadBalancingConfig` JSON array. The registry does not validate the
//! converted JSON with the gRPC LB policy registry; callers (such as CDS
//! resource validation) are responsible for parsing the returned JSON through
//! [`grpc::__unstable::client::load_balancing::ParsedLbConfig`].
//!
//! [gRFC A52]: https://github.com/grpc/proposal/blob/master/A52-xds-custom-lb-policies.md

mod least_request;
mod round_robin;
mod typed_struct;
mod wrr_locality;

use std::collections::HashMap;
use std::fmt::Debug;
use std::sync::LazyLock;

use serde_json::Map;
use serde_json::Value;

pub(crate) use least_request::least_request_config_json;

use crate::generated::envoy_config_cluster_v3_cluster_proto::LoadBalancingPolicyView;

use least_request::LeastRequestFactory;
use round_robin::RoundRobinFactory;
use typed_struct::UdpaTypedStructFactory;
use typed_struct::XdsTypedStructFactory;
use wrr_locality::WrrLocalityFactory;

/// Maximum recursion depth allowed when converting nested xDS
/// `LoadBalancingPolicy` messages (gRFC A52).
const MAX_RECURSION_DEPTH: usize = 16;

static GLOBAL_XDS_LB_POLICY_REGISTRY: LazyLock<XdsLbPolicyRegistry> =
    LazyLock::new(XdsLbPolicyRegistry::with_default_factories);

/// Converter for a single built-in xDS LB policy extension proto type.
pub(crate) trait XdsLbPolicyConfigFactory: Send + Sync + Debug {
    /// Full protobuf message name of the xDS extension (the part of `type_url`
    /// after the last `/`).
    fn name(&self) -> &'static str;

    /// Converts the serialized protobuf `value` bytes of the extension into a
    /// single-entry gRPC `LoadBalancingConfig` JSON object
    /// (`{ "<grpc_policy_name>": <config> }`).
    ///
    /// Returns `Ok(None)` if the extension is unsupported and should be skipped
    /// in favor of subsequent entries in `LoadBalancingPolicy.policies` (for
    /// example, a `TypedStruct` naming an unregistered custom LB policy).
    ///
    /// `recursion_depth` has already been incremented for this policy level;
    /// factories that convert nested `LoadBalancingPolicy` messages should pass
    /// it directly to `registry.convert_to_service_config_recursive`.
    fn convert_xds_lb_policy_config(
        &self,
        registry: &XdsLbPolicyRegistry,
        value: &[u8],
        recursion_depth: usize,
    ) -> Result<Option<Map<String, Value>>, String>;
}

/// Registry of converters mapping xDS `LoadBalancingPolicy` protos to gRPC
/// service-config JSON arrays (gRFC A52).
#[derive(Debug, Default)]
pub(crate) struct XdsLbPolicyRegistry {
    factories: HashMap<&'static str, Box<dyn XdsLbPolicyConfigFactory>>,
}

impl XdsLbPolicyRegistry {
    /// Returns the process-global registry populated with the built-in xDS LB
    /// policy converters.
    pub(crate) fn global() -> &'static Self {
        &GLOBAL_XDS_LB_POLICY_REGISTRY
    }

    /// Creates an empty registry.
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// Creates a registry populated with all built-in A52 converters.
    pub(crate) fn with_default_factories() -> Self {
        let mut registry = Self::new();
        registry.add_factory(RoundRobinFactory);
        registry.add_factory(WrrLocalityFactory);
        registry.add_factory(LeastRequestFactory);
        registry.add_factory(XdsTypedStructFactory);
        registry.add_factory(UdpaTypedStructFactory);
        registry
    }

    /// Registers a converter factory for an xDS LB policy extension type.
    pub(crate) fn add_factory(&mut self, factory: impl XdsLbPolicyConfigFactory + 'static) {
        self.factories.insert(factory.name(), Box::new(factory));
    }

    /// Converts an xDS `LoadBalancingPolicy` message into a gRPC
    /// `LoadBalancingConfig` JSON array, stopping at the first supported
    /// policy.
    ///
    /// Returns an error if a supported policy fails to convert, an entry is
    /// malformed, recursion exceeds 16 levels, or no supported policy is found.
    pub(crate) fn convert_to_service_config(
        &self,
        policy: LoadBalancingPolicyView<'_>,
    ) -> Result<Vec<Value>, String> {
        // Ensure xDS LB policies (such as `xds_wrr_locality_experimental`) are
        // registered before `TypedStruct` lookups check `GLOBAL_LB_REGISTRY`.
        crate::load_balancing::register();
        self.convert_to_service_config_recursive(policy, 0)
    }

    fn convert_to_service_config_recursive(
        &self,
        policy: LoadBalancingPolicyView<'_>,
        recursion_depth: usize,
    ) -> Result<Vec<Value>, String> {
        if recursion_depth >= MAX_RECURSION_DEPTH {
            return Err(format!(
                "exceeded max recursion depth of {MAX_RECURSION_DEPTH}"
            ));
        }

        for (i, entry) in policy.policies().iter().enumerate() {
            let ext = entry.typed_extension_config_opt().ok_or_else(|| {
                format!("load_balancing_policy.policies[{i}] missing typed_extension_config")
            })?;
            let any = ext.typed_config_opt().ok_or_else(|| {
                format!("load_balancing_policy.policies[{i}] missing typed_config")
            })?;
            let type_url = any.type_url().to_str().map_err(|e| {
                format!("load_balancing_policy.policies[{i}] invalid UTF-8 in type_url: {e}")
            })?;
            let type_name = extract_type_name(type_url)
                .map_err(|e| format!("load_balancing_policy.policies[{i}]: {e}"))?;

            if let Some(factory) = self.factories.get(type_name)
                && let Some(config) = factory
                    .convert_xds_lb_policy_config(self, any.value(), recursion_depth + 1)
                    .map_err(|e| format!("load_balancing_policy.policies[{i}]: {e}"))?
            {
                return Ok(vec![Value::Object(config)]);
            }
        }

        Err("no supported load balancing policy found".into())
    }
}

fn single_policy_entry(policy_name: &str, config: Value) -> Map<String, Value> {
    let mut entry = Map::with_capacity(1);
    entry.insert(policy_name.to_string(), config);
    entry
}

/// Extracts the protobuf type name (the substring after the last `/`) from an
/// `Any` or `TypedStruct` `type_url`.
fn extract_type_name(type_url: &str) -> Result<&str, String> {
    let Some((_, type_name)) = type_url.rsplit_once('/') else {
        return Err(format!("invalid type_url '{type_url}': missing '/'"));
    };
    if type_name.is_empty() {
        return Err(format!("invalid type_url '{type_url}': empty type name"));
    }
    Ok(type_name)
}

#[cfg(test)]
mod test_utils {
    use grpc::__unstable::client::load_balancing::ChannelController;
    use grpc::__unstable::client::load_balancing::GLOBAL_LB_REGISTRY;
    use grpc::__unstable::client::load_balancing::LbConfigJson;
    use grpc::__unstable::client::load_balancing::LbPolicy;
    use grpc::__unstable::client::load_balancing::LbPolicyBuilder;
    use grpc::__unstable::client::load_balancing::LbPolicyOptions;
    use grpc::__unstable::client::load_balancing::WorkData;
    use grpc::__unstable::client::name_resolution::ResolverUpdate;
    use protobuf::Serialize;
    use protobuf_well_known_types::Any;
    use protobuf_well_known_types::Struct;
    use protobuf_well_known_types::Value as ProtoValue;

    use crate::generated::envoy_config_cluster_v3_cluster_proto::LoadBalancingPolicy;
    use crate::generated::envoy_config_cluster_v3_cluster_proto::load_balancing_policy::Policy;
    use crate::generated::envoy_config_core_v3_extension_proto::TypedExtensionConfig;
    use crate::generated::envoy_extensions_load_balancing_policies_round_robin_v3_round_robin_proto::RoundRobin;
    use crate::generated::envoy_extensions_load_balancing_policies_wrr_locality_v3_wrr_locality_proto::WrrLocality;
    use crate::generated::xds_type_v3_typed_struct_proto::TypedStruct as XdsTypedStruct;

    #[derive(Debug)]
    struct DummyCustomPolicy;

    impl LbPolicy for DummyCustomPolicy {
        type LbConfig = ();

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
    struct DummyCustomBuilder(&'static str);

    impl LbPolicyBuilder for DummyCustomBuilder {
        type LbPolicy = DummyCustomPolicy;

        fn build(&self, _options: LbPolicyOptions) -> Self::LbPolicy {
            DummyCustomPolicy
        }

        fn name(&self) -> &'static str {
            self.0
        }

        fn parse_config(&self, _config: &LbConfigJson) -> Result<(), String> {
            Ok(())
        }
    }

    pub(super) fn register_dummy_policy(name: &'static str) {
        GLOBAL_LB_REGISTRY.add_builder(DummyCustomBuilder(name));
    }

    pub(super) fn pack_any<M: protobuf::Message>(type_url: &str, msg: &M) -> Any {
        let mut any = Any::new();
        any.set_type_url(type_url);
        any.set_value(msg.serialize().expect("serialize"));
        any
    }

    pub(super) fn policy_entry(any: Any) -> Policy {
        let mut ext = TypedExtensionConfig::new();
        ext.set_name("ext");
        ext.set_typed_config(any);
        let mut policy = Policy::new();
        policy.set_typed_extension_config(ext);
        policy
    }

    pub(super) fn lb_policy(entries: impl IntoIterator<Item = Policy>) -> LoadBalancingPolicy {
        let mut lbp = LoadBalancingPolicy::new();
        for entry in entries {
            lbp.policies_mut().push(entry);
        }
        lbp
    }

    pub(super) fn round_robin_entry() -> Policy {
        policy_entry(pack_any(
            "type.googleapis.com/envoy.extensions.load_balancing_policies.round_robin.v3.RoundRobin",
            &RoundRobin::new(),
        ))
    }

    pub(super) fn wrr_locality_entry(child: LoadBalancingPolicy) -> Policy {
        let mut wrr = WrrLocality::new();
        wrr.set_endpoint_picking_policy(child);
        policy_entry(pack_any(
            "type.googleapis.com/envoy.extensions.load_balancing_policies.wrr_locality.v3.WrrLocality",
            &wrr,
        ))
    }

    pub(super) fn xds_typed_struct_entry(type_url: &str, value: Option<Struct>) -> Policy {
        let mut ts = XdsTypedStruct::new();
        ts.set_type_url(type_url);
        if let Some(v) = value {
            ts.set_value(v);
        }
        policy_entry(pack_any("type.googleapis.com/xds.type.v3.TypedStruct", &ts))
    }

    pub(super) fn proto_num(n: f64) -> ProtoValue {
        let mut v = ProtoValue::new();
        v.set_number_value(n);
        v
    }
}

#[cfg(test)]
mod tests {
    use protobuf_well_known_types::Any;
    use protobuf_well_known_types::Struct;
    use serde_json::json;

    use super::test_utils::*;
    use super::*;
    use crate::generated::envoy_config_cluster_v3_cluster_proto::LoadBalancingPolicy;
    use crate::generated::envoy_config_cluster_v3_cluster_proto::load_balancing_policy::Policy;
    use crate::generated::envoy_config_core_v3_extension_proto::TypedExtensionConfig;
    use crate::generated::envoy_extensions_load_balancing_policies_ring_hash_v3_ring_hash_proto::RingHash;

    #[test]
    fn a52_example_wrr_locality_with_custom_policy_and_fallback() {
        // Mirrors the gRFC A52 Configuration Example: WrrLocality containing
        // [TypedStruct(custom), RoundRobin].
        let mut s = Struct::new();
        s.fields_mut().insert("choiceCount", proto_num(2.0));

        // 1. Unregistered custom policy -> falls back to round_robin.
        let unregistered_lbp = lb_policy([wrr_locality_entry(lb_policy([
            xds_typed_struct_entry(
                "type.googleapis.com/myorg.UnregisteredLeastRequestPolicy",
                Some(s.as_view().to_owned()),
            ),
            round_robin_entry(),
        ]))]);
        assert_eq!(
            XdsLbPolicyRegistry::global()
                .convert_to_service_config(unregistered_lbp.as_view())
                .unwrap(),
            vec![json!({
                "xds_wrr_locality_experimental": {
                    "childPolicy": [{ "round_robin": {} }]
                }
            })]
        );

        // 2. Registered custom policy -> selected over round_robin.
        let custom_name = "myorg.MyCustomLeastRequestPolicy";
        register_dummy_policy(custom_name);
        let registered_lbp = lb_policy([wrr_locality_entry(lb_policy([
            xds_typed_struct_entry(&format!("type.googleapis.com/{custom_name}"), Some(s)),
            round_robin_entry(),
        ]))]);
        assert_eq!(
            XdsLbPolicyRegistry::global()
                .convert_to_service_config(registered_lbp.as_view())
                .unwrap(),
            vec![json!({
                "xds_wrr_locality_experimental": {
                    "childPolicy": [{
                        custom_name: {
                            "choiceCount": 2
                        }
                    }]
                }
            })]
        );
    }

    #[test]
    fn skips_unsupported_extensions_and_stops_at_first_supported() {
        let ring_hash = policy_entry(pack_any(
            "type.googleapis.com/envoy.extensions.load_balancing_policies.ring_hash.v3.RingHash",
            &RingHash::new(),
        ));
        let mut unknown = Any::new();
        unknown.set_type_url("type.googleapis.com/example.UnknownPolicy");
        unknown.set_value(&[0xffu8, 0xfe][..]);
        let unknown_entry = policy_entry(unknown);
        let unregistered_custom =
            xds_typed_struct_entry("type.googleapis.com/myorg.DefinitelyNotRegistered", None);

        // Only unsupported policies -> error.
        let unsupported_only = lb_policy([
            ring_hash.as_view().to_owned(),
            unknown_entry.as_view().to_owned(),
            unregistered_custom.as_view().to_owned(),
        ]);
        let err = XdsLbPolicyRegistry::global()
            .convert_to_service_config(unsupported_only.as_view())
            .unwrap_err();
        assert!(
            err.contains("no supported load balancing policy"),
            "got: {err}"
        );

        // Empty list -> error.
        let empty = LoadBalancingPolicy::new();
        let err = XdsLbPolicyRegistry::global()
            .convert_to_service_config(empty.as_view())
            .unwrap_err();
        assert!(
            err.contains("no supported load balancing policy"),
            "got: {err}"
        );

        // Unsupported entries followed by RoundRobin -> selects RoundRobin and
        // ignores entries after it (even malformed ones).
        let with_fallback = lb_policy([
            ring_hash,
            unknown_entry,
            unregistered_custom,
            round_robin_entry(),
            Policy::new(), // malformed entry after supported one is not inspected
        ]);
        assert_eq!(
            XdsLbPolicyRegistry::global()
                .convert_to_service_config(with_fallback.as_view())
                .unwrap(),
            vec![json!({ "round_robin": {} })]
        );
    }

    #[test]
    fn rejects_malformed_entries_without_falling_through() {
        // Missing typed_extension_config.
        let missing_ext = lb_policy([Policy::new(), round_robin_entry()]);
        let err = XdsLbPolicyRegistry::global()
            .convert_to_service_config(missing_ext.as_view())
            .unwrap_err();
        assert!(err.contains("missing typed_extension_config"), "got: {err}");

        // Missing typed_config.
        let mut p_no_any = Policy::new();
        p_no_any.set_typed_extension_config(TypedExtensionConfig::new());
        let missing_any = lb_policy([p_no_any, round_robin_entry()]);
        let err = XdsLbPolicyRegistry::global()
            .convert_to_service_config(missing_any.as_view())
            .unwrap_err();
        assert!(err.contains("missing typed_config"), "got: {err}");

        // Invalid outer Any.type_url.
        for bad_url in ["", "no_slash", "type.googleapis.com/"] {
            let mut any = Any::new();
            any.set_type_url(bad_url);
            let lbp = lb_policy([policy_entry(any), round_robin_entry()]);
            let err = XdsLbPolicyRegistry::global()
                .convert_to_service_config(lbp.as_view())
                .unwrap_err();
            assert!(
                err.contains("invalid type_url"),
                "url='{bad_url}', got: {err}"
            );
        }
    }

    #[test]
    fn recursion_depth_limit_is_16() {
        fn nested_wrr(wrappers: usize) -> LoadBalancingPolicy {
            let mut current = lb_policy([round_robin_entry()]);
            for _ in 0..wrappers {
                current = lb_policy([wrr_locality_entry(current)]);
            }
            current
        }

        // 15 WrrLocality wrappers + 1 leaf RoundRobin = 16 levels (depths 0..=15): allowed.
        let at_limit = nested_wrr(15);
        assert!(
            XdsLbPolicyRegistry::global()
                .convert_to_service_config(at_limit.as_view())
                .is_ok()
        );

        // 16 WrrLocality wrappers + 1 leaf RoundRobin = 17 levels (hits depth 16): rejected.
        let over_limit = nested_wrr(16);
        let err = XdsLbPolicyRegistry::global()
            .convert_to_service_config(over_limit.as_view())
            .unwrap_err();
        assert!(
            err.contains("exceeded max recursion depth of 16"),
            "got: {err}"
        );

        // Exceeding recursion depth inside a supported WrrLocality must not fall back.
        let mut with_fallback = over_limit;
        with_fallback.policies_mut().push(round_robin_entry());
        let err = XdsLbPolicyRegistry::global()
            .convert_to_service_config(with_fallback.as_view())
            .unwrap_err();
        assert!(
            err.contains("exceeded max recursion depth of 16"),
            "got: {err}"
        );
    }

    #[test]
    fn custom_factory_registration() {
        #[derive(Debug)]
        struct TestFactory;

        impl XdsLbPolicyConfigFactory for TestFactory {
            fn name(&self) -> &'static str {
                "example.v1.CustomExtension"
            }

            fn convert_xds_lb_policy_config(
                &self,
                _registry: &XdsLbPolicyRegistry,
                _value: &[u8],
                _recursion_depth: usize,
            ) -> Result<Option<Map<String, Value>>, String> {
                Ok(Some(single_policy_entry(
                    "custom_grpc_policy",
                    json!({ "ok": true }),
                )))
            }
        }

        let mut registry = XdsLbPolicyRegistry::new();
        registry.add_factory(TestFactory);

        let mut any = Any::new();
        any.set_type_url("type.googleapis.com/example.v1.CustomExtension");
        let lbp = lb_policy([policy_entry(any)]);

        let result = registry
            .convert_to_service_config(lbp.as_view())
            .expect("custom factory should convert");
        assert_eq!(
            result,
            vec![json!({ "custom_grpc_policy": { "ok": true } })]
        );
    }
}
