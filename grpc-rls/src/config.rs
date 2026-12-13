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

//! Configuration of the RLS LB policy.
//!
//! [`RlsLbConfig`] is the validated form of the JSON config of the
//! `rls_experimental` LB policy. Deserializing it checks the config, applies
//! defaults and limits, and selects the child policy.

use std::time::Duration;

use grpc::__internal::client::service_config::GrpcDuration;
use grpc::__unstable::client::load_balancing::ParsedLbConfig;
use grpc::__unstable::client::load_balancing::registry::GLOBAL_LB_REGISTRY;
use grpc::__unstable::client::name_resolution::Target;
use grpc::__unstable::client::name_resolution::registry::global_registry;
use serde::Deserialize;
use serde::Deserializer;
use serde_json::Map;
use serde_json::Value;

use crate::keys::KeyBuilderMap;

/// Timeout of RLS requests when `lookupServiceTimeout` is not set.
const DEFAULT_LOOKUP_SERVICE_TIMEOUT: Duration = Duration::from_secs(10);

/// Value of `maxAge` and `staleAge` when not set. Also the upper limit of
/// `staleAge`, and of `maxAge` when `staleAge` is not set.
const MAX_AGE_LIMIT: Duration = Duration::from_secs(5 * 60);

/// Upper limit of `cacheSizeBytes`.
const MAX_CACHE_SIZE_BYTES: usize = 5 * 1024 * 1024;

/// Target used to validate the child policy config when there is no
/// `defaultTarget`.
const FAKE_TARGET: &str = "fake_target_field_value";

/// JSON form of the `rls_experimental` LB policy config.
///
/// Holds unvalidated config, so it is private to this module: other modules
/// only see the validated [`RlsLbConfig`].
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RlsLbConfigSerde {
    route_lookup_config: RouteLookupConfigSerde,
    route_lookup_channel_service_config: Option<Value>,
    child_policy: Vec<Value>,
    child_policy_config_target_field_name: String,
}

/// JSON form of `grpc.lookup.v1.RouteLookupConfig`.
///
/// `cacheSizeBytes` is kept as JSON and parsed by validation, because proto3
/// JSON allows `int64` values as either a number or a string.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RouteLookupConfigSerde {
    grpc_keybuilders: KeyBuilderMap,
    lookup_service: String,
    lookup_service_timeout: Option<GrpcDuration>,
    max_age: Option<GrpcDuration>,
    stale_age: Option<GrpcDuration>,
    cache_size_bytes: Value,
    default_target: Option<String>,
}

/// Validated config of the `rls_experimental` LB policy.
///
/// Created by deserializing the JSON config, which validates it;
/// deserialization fails with a description of the first invalid field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RlsLbConfig {
    /// How to reach the RLS server and cache its responses.
    pub(crate) route_lookup: RouteLookupConfig,
    /// The policy that routes RPCs to an RLS target.
    pub(crate) child_policy: ChildPolicyConfig,
}

/// Validated `routeLookupConfig` section of the RLS LB policy config, with
/// defaults and limits applied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RouteLookupConfig {
    /// Key builders for constructing the RLS request key map for each RPC.
    pub(crate) key_builders: KeyBuilderMap,
    /// Target URI of the RLS server.
    pub(crate) lookup_service: String,
    /// Timeout of each RLS request.
    pub(crate) lookup_service_timeout: Duration,
    /// How long a cached RLS response may be used.
    pub(crate) max_age: Duration,
    /// Age after which a cached RLS response is refreshed when it is used.
    /// Never more than `max_age`.
    pub(crate) stale_age: Duration,
    /// Limit on the size of the RLS cache, in bytes.
    pub(crate) cache_size_bytes: usize,
    /// Target to route to when there is no usable RLS response.
    pub(crate) default_target: Option<String>,
}

/// The child policy chosen from the `childPolicy` list: the first one that is
/// registered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ChildPolicyConfig {
    policy_name: String,
    /// The config of the policy as written, without the target.
    config: Map<String, Value>,
    /// The field of `config` that is set to the target.
    target_field_name: String,
}

impl<'de> Deserialize<'de> for RlsLbConfig {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let config = RlsLbConfigSerde::deserialize(deserializer)?;
        Self::new(config).map_err(serde::de::Error::custom)
    }
}

impl RlsLbConfig {
    /// Validates `config`.
    ///
    /// Returns a description of the first invalid field on failure, e.g.
    /// `routeLookupConfig.lookupService: must be non-empty`.
    fn new(config: RlsLbConfigSerde) -> Result<Self, String> {
        let RlsLbConfigSerde {
            route_lookup_config,
            route_lookup_channel_service_config,
            child_policy,
            child_policy_config_target_field_name,
        } = config;

        // Errors below this point are relative to the section, so its name is
        // added once, here.
        let route_lookup = RouteLookupConfig::new(route_lookup_config)
            .map_err(|err| format!("routeLookupConfig.{err}"))?;

        // TODO: Accept a service config for the RLS channel, and validate it
        // here, once the gRPC channel supports service configs. Until then
        // only an empty one is accepted, so that it is never silently ignored.
        match route_lookup_channel_service_config {
            None => {}
            Some(Value::Object(fields)) if fields.is_empty() => {}
            Some(Value::Object(_)) => {
                return Err("routeLookupChannelServiceConfig: not supported yet".to_string());
            }
            Some(_) => {
                return Err("routeLookupChannelServiceConfig: must be an object".to_string());
            }
        }

        if child_policy_config_target_field_name.is_empty() {
            return Err("childPolicyConfigTargetFieldName: must be non-empty".to_string());
        }
        let validation_target = route_lookup
            .default_target
            .as_deref()
            .unwrap_or(FAKE_TARGET);
        let child_policy = ChildPolicyConfig::new(
            child_policy,
            child_policy_config_target_field_name,
            validation_target,
        )
        .map_err(|err| format!("childPolicy{err}"))?;

        Ok(Self {
            route_lookup,
            child_policy,
        })
    }
}

impl RouteLookupConfig {
    /// Validates `config` and applies defaults and limits.
    ///
    /// Returns an error relative to `routeLookupConfig` on failure, e.g.
    /// `lookupService: must be non-empty`.
    fn new(config: RouteLookupConfigSerde) -> Result<Self, String> {
        let RouteLookupConfigSerde {
            grpc_keybuilders,
            lookup_service,
            lookup_service_timeout,
            max_age,
            stale_age,
            cache_size_bytes,
            default_target,
        } = config;

        validate_lookup_service(&lookup_service).map_err(|err| format!("lookupService: {err}"))?;
        let lookup_service_timeout =
            non_zero_duration(lookup_service_timeout).unwrap_or(DEFAULT_LOOKUP_SERVICE_TIMEOUT);
        let (max_age, stale_age) =
            effective_ages(non_zero_duration(max_age), non_zero_duration(stale_age))?;
        let cache_size_bytes =
            parse_cache_size(cache_size_bytes).map_err(|err| format!("cacheSizeBytes: {err}"))?;
        if default_target.as_deref() == Some("") {
            return Err("defaultTarget: must be non-empty if set".to_string());
        }

        Ok(Self {
            key_builders: grpc_keybuilders,
            lookup_service,
            lookup_service_timeout,
            max_age,
            stale_age,
            cache_size_bytes,
            default_target,
        })
    }
}

impl ChildPolicyConfig {
    /// Selects the first entry of `policies` whose policy is registered,
    /// validates its config via [`ParsedLbConfig`] with the target set to
    /// `validation_target`, and returns early without inspecting later entries.
    ///
    /// Returns an error relative to `childPolicy` on failure, e.g.
    /// `[0]: must be an object with exactly one policy`.
    fn new(
        policies: Vec<Value>,
        target_field_name: String,
        validation_target: &str,
    ) -> Result<Self, String> {
        if policies.is_empty() {
            return Err(": must be non-empty".to_string());
        }
        for (index, policy) in policies.into_iter().enumerate() {
            let Value::Object(policy) = policy else {
                return Err(format!(
                    "[{index}]: must be an object with exactly one policy"
                ));
            };
            let mut policy = policy.into_iter();
            let (Some((policy_name, config)), None) = (policy.next(), policy.next()) else {
                return Err(format!(
                    "[{index}]: must be an object with exactly one policy"
                ));
            };
            if GLOBAL_LB_REGISTRY.get_policy(&policy_name).is_none() {
                continue;
            }
            let Value::Object(config) = config else {
                return Err(format!("[{index}].{policy_name}: must be an object"));
            };

            let child_policy = Self {
                policy_name,
                config,
                target_field_name,
            };
            // Validate in the form the child policy receives it for each
            // target, because the target field may be required.
            serde_json::from_value::<ParsedLbConfig>(child_policy.for_target(validation_target))
                .map_err(|err| format!("[{index}].{}: {err}", child_policy.policy_name))?;
            return Ok(child_policy);
        }
        Err(": no supported policy found".to_string())
    }

    /// Returns the load balancing config list for the child policy that routes
    /// to `target`: the chosen policy's config with its target field set to
    /// `target`.
    pub(crate) fn for_target(&self, target: &str) -> Value {
        let mut config = self.config.clone();
        config.insert(
            self.target_field_name.clone(),
            Value::String(target.to_owned()),
        );
        Value::Array(vec![Value::Object(Map::from_iter([(
            self.policy_name.clone(),
            Value::Object(config),
        )]))])
    }
}

/// Validates `lookupService`: must be non-empty, parse as a target URI, use a
/// registered resolver scheme, and be accepted by that resolver's
/// `is_valid_uri`.
fn validate_lookup_service(lookup_service: &str) -> Result<(), String> {
    if lookup_service.is_empty() {
        return Err("must be non-empty".to_string());
    }
    // TODO: Support targets without a scheme using the channel's default scheme
    // once default-scheme resolution is supported in `Channel`.
    let target: Target = lookup_service
        .parse()
        .map_err(|err| format!("must be a valid target URI: {err}"))?;
    let Some(resolver) = global_registry().get(target.scheme()) else {
        return Err(format!("unregistered scheme \"{}\"", target.scheme()));
    };
    if !resolver.is_valid_uri(&target) {
        return Err("invalid URI for resolver".to_string());
    }
    Ok(())
}

/// Returns `None` for a missing or zero duration: as in protobuf, a zero
/// duration is the same as an unset one.
fn non_zero_duration(duration: Option<GrpcDuration>) -> Option<Duration> {
    duration.map(Duration::from).filter(|d| !d.is_zero())
}

/// Returns the `(max_age, stale_age)` to use for the configured `maxAge` and
/// `staleAge`, where `None` means not set.
fn effective_ages(
    max_age: Option<Duration>,
    stale_age: Option<Duration>,
) -> Result<(Duration, Duration), String> {
    match (max_age, stale_age) {
        (None, Some(_)) => Err("maxAge: must be set if staleAge is set".to_string()),
        (None, None) => Ok((MAX_AGE_LIMIT, MAX_AGE_LIMIT)),
        // Without a stale age, entries are only refreshed when they expire, so
        // the max age is limited to keep bad responses from living too long.
        (Some(max_age), None) => {
            let max_age = max_age.min(MAX_AGE_LIMIT);
            Ok((max_age, max_age))
        }
        (Some(max_age), Some(stale_age)) => {
            Ok((max_age, stale_age.min(MAX_AGE_LIMIT).min(max_age)))
        }
    }
}

/// Parses `cacheSizeBytes`, a required positive int64 that JSON may hold as a
/// number or as a string, and limits it to [`MAX_CACHE_SIZE_BYTES`].
fn parse_cache_size(value: Value) -> Result<usize, String> {
    let size = match value {
        Value::Number(number) => number.as_i64(),
        Value::String(string) if !string.starts_with('+') => string.parse::<i64>().ok(),
        _ => None,
    };
    let Some(size) = size else {
        return Err("must be an integer, as a number or a string".to_string());
    };
    if size <= 0 {
        return Err("must be greater than 0".to_string());
    }
    // A size that doesn't fit in `usize` is above the limit.
    Ok(usize::try_from(size).map_or(MAX_CACHE_SIZE_BYTES, |size| size.min(MAX_CACHE_SIZE_BYTES)))
}

#[cfg(test)]
mod tests {
    use std::sync::Once;

    use grpc::__unstable::client::load_balancing::ChannelController;
    use grpc::__unstable::client::load_balancing::LbConfigJson;
    use grpc::__unstable::client::load_balancing::LbPolicy;
    use grpc::__unstable::client::load_balancing::LbPolicyBuilder;
    use grpc::__unstable::client::load_balancing::LbPolicyOptions;
    use grpc::__unstable::client::load_balancing::WorkData;
    use grpc::__unstable::client::name_resolution::Resolver;
    use grpc::__unstable::client::name_resolution::ResolverBuilder;
    use grpc::__unstable::client::name_resolution::ResolverOptions;
    use grpc::__unstable::client::name_resolution::ResolverUpdate;
    use serde_json::json;

    use super::*;

    /// Scheme of the resolver registered by [`register_test_resolver`].
    const TEST_RESOLVER_SCHEME: &str = "rls-config-test";

    /// A target path rejected by [`TestResolverBuilder::is_valid_uri`].
    const INVALID_RESOLVER_PATH: &str = "/invalid";

    /// Name of the child policy registered by [`register_test_child_policy`].
    const TEST_CHILD_POLICY: &str = "rls_config_test_child";

    struct TestResolverBuilder;

    impl ResolverBuilder for TestResolverBuilder {
        fn build(&self, _target: &Target, _options: ResolverOptions) -> Box<dyn Resolver> {
            unimplemented!("config validation does not build resolvers")
        }

        fn scheme(&self) -> &'static str {
            TEST_RESOLVER_SCHEME
        }

        fn is_valid_uri(&self, uri: &Target) -> bool {
            uri.path() != INVALID_RESOLVER_PATH
        }
    }

    fn register_test_resolver() {
        static REGISTER: Once = Once::new();
        REGISTER.call_once(|| {
            global_registry().add_builder(Box::new(TestResolverBuilder));
        });
    }

    /// A target that the test child policy rejects.
    const REJECTED_TARGET: &str = "rejected.example.com";

    /// Config of the test child policy. `target` is required, so the config is
    /// only valid once the RLS policy has set the target field.
    #[derive(Debug, Deserialize)]
    struct TestChildConfig {
        target: String,
    }

    #[derive(Debug)]
    struct TestChildBuilder;

    impl LbPolicyBuilder for TestChildBuilder {
        type LbPolicy = TestChildPolicy;

        fn build(&self, _options: LbPolicyOptions) -> TestChildPolicy {
            TestChildPolicy
        }

        fn name(&self) -> &'static str {
            TEST_CHILD_POLICY
        }

        fn parse_config(&self, config: &LbConfigJson) -> Result<TestChildConfig, String> {
            let config: TestChildConfig = config.convert_to().map_err(|err| err.to_string())?;
            if config.target == REJECTED_TARGET {
                return Err(format!("target \"{REJECTED_TARGET}\" is rejected"));
            }
            Ok(config)
        }
    }

    #[derive(Debug)]
    struct TestChildPolicy;

    impl LbPolicy for TestChildPolicy {
        type LbConfig = TestChildConfig;

        fn resolver_update(
            &mut self,
            _update: ResolverUpdate,
            _config: &TestChildConfig,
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

    fn register_test_child_policy() {
        GLOBAL_LB_REGISTRY.add_builder(TestChildBuilder);
    }

    /// Deserializes an RLS LB policy config, the same way the LB policy
    /// builder will.
    fn parse(config: Value) -> Result<RlsLbConfig, String> {
        register_test_resolver();
        serde_json::from_value(config).map_err(|err| err.to_string())
    }

    /// A valid config with only the required fields.
    fn minimal_config() -> Value {
        json!({
            "routeLookupConfig": {
                "grpcKeybuilders": [{ "names": [{ "service": "test.Service" }] }],
                "lookupService": format!("{TEST_RESOLVER_SCHEME}:///rls.example.com"),
                "cacheSizeBytes": 1000,
            },
            "childPolicy": [{ "round_robin": {} }],
            "childPolicyConfigTargetFieldName": "serviceName",
        })
    }

    /// Returns the object `config` with each field of the object `fields` set,
    /// or removed if its value is null.
    fn with_fields(mut config: Value, fields: Value) -> Value {
        let object = config.as_object_mut().expect("config is an object");
        let Value::Object(fields) = fields else {
            panic!("fields must be an object");
        };
        for (name, value) in fields {
            if value.is_null() {
                object.remove(&name);
            } else {
                object.insert(name, value);
            }
        }
        config
    }

    /// Returns [`minimal_config`] with top-level `fields` set or removed.
    fn with_policy_fields(fields: Value) -> Value {
        with_fields(minimal_config(), fields)
    }

    /// Returns [`minimal_config`] with `fields` of its `routeLookupConfig` set
    /// or removed.
    fn with_route_lookup_fields(fields: Value) -> Value {
        let mut config = minimal_config();
        let route_lookup = config["routeLookupConfig"].take();
        config["routeLookupConfig"] = with_fields(route_lookup, fields);
        config
    }

    #[test]
    fn minimal_config_gets_defaults() {
        let config = parse(minimal_config()).unwrap();
        assert_eq!(
            config.route_lookup,
            RouteLookupConfig {
                key_builders: serde_json::from_value(json!([
                    { "names": [{ "service": "test.Service" }] }
                ]))
                .unwrap(),
                lookup_service: format!("{TEST_RESOLVER_SCHEME}:///rls.example.com"),
                lookup_service_timeout: Duration::from_secs(10),
                max_age: Duration::from_secs(300),
                stale_age: Duration::from_secs(300),
                cache_size_bytes: 1000,
                default_target: None,
            }
        );
        assert_eq!(
            config.child_policy.for_target("backend"),
            json!([{ "round_robin": { "serviceName": "backend" } }])
        );
    }

    #[test]
    fn all_fields_are_parsed_and_unknown_fields_ignored() {
        let key_builders = json!([{
            "names": [{ "service": "test.Service", "method": "Call" }],
            "headers": [{ "key": "k", "names": ["h"] }],
        }]);
        let config = parse(json!({
            "routeLookupConfig": {
                "grpcKeybuilders": key_builders,
                "lookupService": format!("{TEST_RESOLVER_SCHEME}:///rls.example.com:443"),
                "lookupServiceTimeout": "2.5s",
                "maxAge": "120s",
                "staleAge": "60s",
                "cacheSizeBytes": "4096",
                "defaultTarget": "default.example.com",
                "httpKeybuilders": [{ "hostPatterns": ["example.com"] }],
                "validTargets": ["a.example.com"],
                "unknownField": 1,
            },
            "routeLookupChannelServiceConfig": {},
            "childPolicy": [{ "pick_first": { "shuffleAddressList": true } }],
            "childPolicyConfigTargetFieldName": "serviceName",
            "unknownField": { "nested": [] },
        }))
        .unwrap();
        assert_eq!(
            config.route_lookup,
            RouteLookupConfig {
                key_builders: serde_json::from_value(key_builders).unwrap(),
                lookup_service: format!("{TEST_RESOLVER_SCHEME}:///rls.example.com:443"),
                lookup_service_timeout: Duration::from_millis(2500),
                max_age: Duration::from_secs(120),
                stale_age: Duration::from_secs(60),
                cache_size_bytes: 4096,
                default_target: Some("default.example.com".to_string()),
            }
        );
        assert_eq!(
            config.child_policy.for_target("backend"),
            json!([{ "pick_first": { "shuffleAddressList": true, "serviceName": "backend" } }])
        );
    }

    #[test]
    fn zero_lookup_service_timeout_is_the_default() {
        let config = parse(with_route_lookup_fields(
            json!({ "lookupServiceTimeout": "0s" }),
        ))
        .unwrap();
        assert_eq!(
            config.route_lookup.lookup_service_timeout,
            DEFAULT_LOOKUP_SERVICE_TIMEOUT
        );
    }

    #[test]
    fn age_cases() {
        struct TestCase {
            name: &'static str,
            max_age: Option<&'static str>,
            stale_age: Option<&'static str>,
            want_max_age: Duration,
            want_stale_age: Duration,
        }

        let cases = [
            TestCase {
                name: "neither_set",
                max_age: None,
                stale_age: None,
                want_max_age: Duration::from_secs(300),
                want_stale_age: Duration::from_secs(300),
            },
            TestCase {
                name: "max_age_only",
                max_age: Some("10s"),
                stale_age: None,
                want_max_age: Duration::from_secs(10),
                want_stale_age: Duration::from_secs(10),
            },
            TestCase {
                name: "max_age_only_is_clamped",
                max_age: Some("600s"),
                stale_age: None,
                want_max_age: Duration::from_secs(300),
                want_stale_age: Duration::from_secs(300),
            },
            // A stale age lifts the limit on the max age.
            TestCase {
                name: "max_age_with_stale_age_is_not_clamped",
                max_age: Some("600s"),
                stale_age: Some("120s"),
                want_max_age: Duration::from_secs(600),
                want_stale_age: Duration::from_secs(120),
            },
            TestCase {
                name: "stale_age_is_clamped",
                max_age: Some("600s"),
                stale_age: Some("420s"),
                want_max_age: Duration::from_secs(600),
                want_stale_age: Duration::from_secs(300),
            },
            TestCase {
                name: "stale_age_above_max_age",
                max_age: Some("60s"),
                stale_age: Some("120s"),
                want_max_age: Duration::from_secs(60),
                want_stale_age: Duration::from_secs(60),
            },
            // A zero duration is the same as an unset one.
            TestCase {
                name: "zero_ages",
                max_age: Some("0s"),
                stale_age: Some("0s"),
                want_max_age: Duration::from_secs(300),
                want_stale_age: Duration::from_secs(300),
            },
            TestCase {
                name: "zero_stale_age_does_not_lift_the_limit",
                max_age: Some("600s"),
                stale_age: Some("0s"),
                want_max_age: Duration::from_secs(300),
                want_stale_age: Duration::from_secs(300),
            },
        ];

        for case in cases {
            let config = parse(with_route_lookup_fields(json!({
                "maxAge": case.max_age,
                "staleAge": case.stale_age,
            })))
            .unwrap_or_else(|err| panic!("case {}: {err}", case.name));
            assert_eq!(
                (config.route_lookup.max_age, config.route_lookup.stale_age),
                (case.want_max_age, case.want_stale_age),
                "case {}",
                case.name
            );
        }
    }

    #[test]
    fn cache_size_bytes_cases() {
        struct TestCase {
            name: &'static str,
            cache_size_bytes: Value,
            want: usize,
        }

        let cases = [
            TestCase {
                name: "number",
                cache_size_bytes: json!(1),
                want: 1,
            },
            TestCase {
                name: "string",
                cache_size_bytes: json!("2048"),
                want: 2048,
            },
            TestCase {
                name: "at_limit",
                cache_size_bytes: json!(MAX_CACHE_SIZE_BYTES),
                want: MAX_CACHE_SIZE_BYTES,
            },
            TestCase {
                name: "above_limit",
                cache_size_bytes: json!(MAX_CACHE_SIZE_BYTES + 1),
                want: MAX_CACHE_SIZE_BYTES,
            },
            TestCase {
                name: "max_int64_string",
                cache_size_bytes: json!("9223372036854775807"),
                want: MAX_CACHE_SIZE_BYTES,
            },
        ];

        for case in cases {
            let config = parse(with_route_lookup_fields(json!({
                "cacheSizeBytes": case.cache_size_bytes,
            })))
            .unwrap_or_else(|err| panic!("case {}: {err}", case.name));
            assert_eq!(
                config.route_lookup.cache_size_bytes, case.want,
                "case {}",
                case.name
            );
        }
    }

    #[test]
    fn rejects_invalid_config() {
        struct TestCase {
            name: &'static str,
            config: Value,
            want_err: &'static str,
        }

        register_test_child_policy();
        let cases = [
            TestCase {
                name: "no_route_lookup_config",
                config: with_policy_fields(json!({ "routeLookupConfig": null })),
                want_err: "missing field `routeLookupConfig`",
            },
            TestCase {
                name: "no_grpc_keybuilders",
                config: with_route_lookup_fields(json!({ "grpcKeybuilders": null })),
                want_err: "missing field `grpcKeybuilders`",
            },
            TestCase {
                name: "empty_grpc_keybuilders",
                config: with_route_lookup_fields(json!({ "grpcKeybuilders": [] })),
                want_err: "grpcKeybuilders: must be non-empty",
            },
            TestCase {
                name: "grpc_keybuilders_not_an_array",
                config: with_route_lookup_fields(json!({ "grpcKeybuilders": {} })),
                want_err: "invalid type: map, expected a sequence",
            },
            TestCase {
                name: "invalid_grpc_keybuilder",
                config: with_route_lookup_fields(json!({ "grpcKeybuilders": [{}] })),
                want_err: "grpcKeybuilders[0].names: must be non-empty",
            },
            TestCase {
                name: "no_lookup_service",
                config: with_route_lookup_fields(json!({ "lookupService": null })),
                want_err: "missing field `lookupService`",
            },
            TestCase {
                name: "empty_lookup_service",
                config: with_route_lookup_fields(json!({ "lookupService": "" })),
                want_err: "routeLookupConfig.lookupService: must be non-empty",
            },
            TestCase {
                name: "invalid_lookup_service_uri",
                config: with_route_lookup_fields(json!({ "lookupService": "rls.example.com" })),
                want_err: "routeLookupConfig.lookupService: must be a valid target URI: relative URL without a base",
            },
            TestCase {
                name: "unregistered_lookup_service_scheme",
                config: with_route_lookup_fields(
                    json!({ "lookupService": "unknown:///rls.example.com" }),
                ),
                want_err: "routeLookupConfig.lookupService: unregistered scheme \"unknown\"",
            },
            TestCase {
                name: "lookup_service_rejected_by_resolver",
                config: with_route_lookup_fields(json!({
                    "lookupService": format!("{TEST_RESOLVER_SCHEME}://{INVALID_RESOLVER_PATH}"),
                })),
                want_err: "routeLookupConfig.lookupService: invalid URI for resolver",
            },
            TestCase {
                name: "invalid_lookup_service_timeout",
                config: with_route_lookup_fields(json!({ "lookupServiceTimeout": "5" })),
                want_err: "invalid duration string",
            },
            TestCase {
                name: "invalid_max_age",
                config: with_route_lookup_fields(json!({ "maxAge": "1m" })),
                want_err: "invalid duration string",
            },
            TestCase {
                name: "invalid_stale_age",
                config: with_route_lookup_fields(json!({ "maxAge": "10s", "staleAge": "-1s" })),
                want_err: "failed to parse seconds: invalid digit found in string",
            },
            TestCase {
                name: "stale_age_without_max_age",
                config: with_route_lookup_fields(json!({ "staleAge": "10s" })),
                want_err: "routeLookupConfig.maxAge: must be set if staleAge is set",
            },
            TestCase {
                name: "stale_age_with_zero_max_age",
                config: with_route_lookup_fields(json!({ "maxAge": "0s", "staleAge": "10s" })),
                want_err: "routeLookupConfig.maxAge: must be set if staleAge is set",
            },
            TestCase {
                name: "no_cache_size_bytes",
                config: with_route_lookup_fields(json!({ "cacheSizeBytes": null })),
                want_err: "missing field `cacheSizeBytes`",
            },
            TestCase {
                name: "zero_cache_size_bytes",
                config: with_route_lookup_fields(json!({ "cacheSizeBytes": 0 })),
                want_err: "routeLookupConfig.cacheSizeBytes: must be greater than 0",
            },
            TestCase {
                name: "negative_cache_size_bytes",
                config: with_route_lookup_fields(json!({ "cacheSizeBytes": "-5" })),
                want_err: "routeLookupConfig.cacheSizeBytes: must be greater than 0",
            },
            TestCase {
                name: "fractional_cache_size_bytes",
                config: with_route_lookup_fields(json!({ "cacheSizeBytes": 1.5 })),
                want_err: "routeLookupConfig.cacheSizeBytes: must be an integer, as a number or a string",
            },
            TestCase {
                name: "non_numeric_cache_size_bytes",
                config: with_route_lookup_fields(json!({ "cacheSizeBytes": "1k" })),
                want_err: "routeLookupConfig.cacheSizeBytes: must be an integer, as a number or a string",
            },
            TestCase {
                name: "cache_size_bytes_with_plus_sign",
                config: with_route_lookup_fields(json!({ "cacheSizeBytes": "+5" })),
                want_err: "routeLookupConfig.cacheSizeBytes: must be an integer, as a number or a string",
            },
            TestCase {
                name: "empty_default_target",
                config: with_route_lookup_fields(json!({ "defaultTarget": "" })),
                want_err: "routeLookupConfig.defaultTarget: must be non-empty if set",
            },
            TestCase {
                name: "channel_service_config",
                config: with_policy_fields(json!({
                    "routeLookupChannelServiceConfig": {
                        "loadBalancingConfig": [{ "round_robin": {} }],
                    },
                })),
                want_err: "routeLookupChannelServiceConfig: not supported yet",
            },
            TestCase {
                name: "channel_service_config_not_an_object",
                config: with_policy_fields(json!({ "routeLookupChannelServiceConfig": "{}" })),
                want_err: "routeLookupChannelServiceConfig: must be an object",
            },
            TestCase {
                name: "no_target_field_name",
                config: with_policy_fields(json!({ "childPolicyConfigTargetFieldName": null })),
                want_err: "missing field `childPolicyConfigTargetFieldName`",
            },
            TestCase {
                name: "empty_target_field_name",
                config: with_policy_fields(json!({ "childPolicyConfigTargetFieldName": "" })),
                want_err: "childPolicyConfigTargetFieldName: must be non-empty",
            },
            TestCase {
                name: "no_child_policy",
                config: with_policy_fields(json!({ "childPolicy": null })),
                want_err: "missing field `childPolicy`",
            },
            TestCase {
                name: "empty_child_policy",
                config: with_policy_fields(json!({ "childPolicy": [] })),
                want_err: "childPolicy: must be non-empty",
            },
            TestCase {
                name: "child_policy_entry_not_an_object",
                config: with_policy_fields(json!({ "childPolicy": ["round_robin"] })),
                want_err: "childPolicy[0]: must be an object with exactly one policy",
            },
            TestCase {
                name: "child_policy_entry_without_a_policy",
                config: with_policy_fields(json!({ "childPolicy": [{}] })),
                want_err: "childPolicy[0]: must be an object with exactly one policy",
            },
            // Entries are checked in order, up to the first registered policy.
            TestCase {
                name: "child_policy_entry_with_two_policies",
                config: with_policy_fields(json!({
                    "childPolicy": [
                        { "unknown_policy": {} },
                        { "pick_first": {}, "round_robin": {} },
                    ],
                })),
                want_err: "childPolicy[1]: must be an object with exactly one policy",
            },
            TestCase {
                name: "child_policy_config_not_an_object",
                config: with_policy_fields(json!({ "childPolicy": [{ "round_robin": [] }] })),
                want_err: "childPolicy[0].round_robin: must be an object",
            },
            TestCase {
                name: "no_registered_child_policy",
                config: with_policy_fields(json!({
                    "childPolicy": [{ "unknown_policy": {} }, { "other_unknown_policy": {} }],
                })),
                want_err: "childPolicy: no supported policy found",
            },
            // The test child policy requires a `target` field, which is not
            // the field the RLS policy is told to set here.
            TestCase {
                name: "invalid_child_policy_config",
                config: with_policy_fields(json!({
                    "childPolicy": [{ "unknown_policy": {} }, { TEST_CHILD_POLICY: {} }],
                    "childPolicyConfigTargetFieldName": "serviceName",
                })),
                want_err: "childPolicy[1].rls_config_test_child: missing field `target`",
            },
        ];

        for case in cases {
            let got = parse(case.config);
            assert_eq!(got, Err(case.want_err.to_string()), "case {}", case.name);
        }
    }

    #[test]
    fn first_registered_child_policy_is_selected() {
        let config = parse(with_policy_fields(json!({
            "childPolicy": [
                { "unknown_policy": "ignored" },
                { "pick_first": { "shuffleAddressList": true } },
                // Entries after the first registered policy are not inspected.
                "invalid_entry_after_selected",
            ],
        })))
        .unwrap();
        assert_eq!(
            config.child_policy.for_target("backend"),
            json!([{ "pick_first": { "shuffleAddressList": true, "serviceName": "backend" } }])
        );
    }

    #[test]
    fn for_target_replaces_configured_target_field() {
        let config = parse(with_policy_fields(json!({
            "childPolicy": [{ "round_robin": { "serviceName": "from-config", "other": 1 } }],
        })))
        .unwrap();
        assert_eq!(
            config.child_policy.for_target("backend"),
            json!([{ "round_robin": { "serviceName": "backend", "other": 1 } }])
        );
    }

    #[test]
    fn child_policy_config_is_validated_with_target_field_set() {
        register_test_child_policy();
        let child_policy_fields = json!({
            "childPolicy": [{ TEST_CHILD_POLICY: {} }],
            "childPolicyConfigTargetFieldName": "target",
        });

        // Without a default target, a placeholder target is used.
        let config = parse(with_policy_fields(child_policy_fields.clone())).unwrap();
        assert_eq!(
            config.child_policy.for_target("backend"),
            json!([{ TEST_CHILD_POLICY: { "target": "backend" } }])
        );

        // With a default target, the child policy must accept it.
        let config = with_fields(
            with_route_lookup_fields(json!({ "defaultTarget": "default.example.com" })),
            child_policy_fields.clone(),
        );
        assert!(parse(config).is_ok());

        let config = with_fields(
            with_route_lookup_fields(json!({ "defaultTarget": REJECTED_TARGET })),
            child_policy_fields,
        );
        assert_eq!(
            parse(config),
            Err(format!(
                "childPolicy[0].{TEST_CHILD_POLICY}: target \"{REJECTED_TARGET}\" is rejected"
            ))
        );
    }
}
