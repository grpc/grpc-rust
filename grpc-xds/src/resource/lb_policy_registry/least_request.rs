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

//! xDS `LeastRequest` LB policy config factory ([gRFC A48], [gRFC A52]).
//!
//! [gRFC A48]: https://github.com/grpc/proposal/blob/master/A48-xds-least-request-lb-policy.md
//! [gRFC A52]: https://github.com/grpc/proposal/blob/master/A52-xds-custom-lb-policies.md

use grpc::__unstable::client::load_balancing::least_request::POLICY_NAME as LEAST_REQUEST_POLICY_NAME;
use protobuf::Parse;
use serde_json::Map;
use serde_json::Value;

use super::XdsLbPolicyConfigFactory;
use super::XdsLbPolicyRegistry;
use super::single_policy_entry;
use crate::generated::envoy_extensions_load_balancing_policies_least_request_v3_least_request_proto::LeastRequest;

/// Minimum allowed `choice_count` in xDS `LeastRequest` /
/// `LeastRequestLbConfig` per gRFC A48 and Envoy validation rules (`gte: 2`).
const LEAST_REQUEST_MIN_CHOICE_COUNT: u32 = 2;

const LEAST_REQUEST_TYPE_NAME: &str =
    "envoy.extensions.load_balancing_policies.least_request.v3.LeastRequest";

/// Converts an optional xDS `choice_count` into the JSON config object for
/// `least_request_experimental`.
///
/// Shared between the A52 `LeastRequest` extension factory and legacy
/// `Cluster.lb_policy = LEAST_REQUEST` handling.
pub(crate) fn least_request_config_json(choice_count: Option<u32>) -> Result<Value, String> {
    let mut map = Map::new();
    if let Some(count) = choice_count {
        if count < LEAST_REQUEST_MIN_CHOICE_COUNT {
            return Err(format!(
                "least_request choice_count must be at least {LEAST_REQUEST_MIN_CHOICE_COUNT}, got {count}"
            ));
        }
        map.insert("choiceCount".to_string(), Value::from(count));
    }
    Ok(Value::Object(map))
}

#[derive(Debug)]
pub(super) struct LeastRequestFactory;

impl XdsLbPolicyConfigFactory for LeastRequestFactory {
    fn name(&self) -> &'static str {
        LEAST_REQUEST_TYPE_NAME
    }

    fn convert_xds_lb_policy_config(
        &self,
        _registry: &XdsLbPolicyRegistry,
        value: &[u8],
        _recursion_depth: usize,
    ) -> Result<Option<Map<String, Value>>, String> {
        let lr = LeastRequest::parse(value)
            .map_err(|e| format!("failed to decode {LEAST_REQUEST_TYPE_NAME}: {e}"))?;
        let config = least_request_config_json(lr.choice_count_opt().map(|v| v.value()))?;
        Ok(Some(single_policy_entry(LEAST_REQUEST_POLICY_NAME, config)))
    }
}

#[cfg(test)]
mod tests {
    use protobuf_well_known_types::Any;
    use protobuf_well_known_types::UInt32Value;
    use serde_json::json;

    use super::*;
    use crate::generated::envoy_config_cluster_v3_cluster_proto::load_balancing_policy::Policy;
    use crate::resource::lb_policy_registry::test_utils::*;

    fn least_request_entry(choice_count: Option<u32>) -> Policy {
        let mut lr = LeastRequest::new();
        if let Some(count) = choice_count {
            let mut val = UInt32Value::new();
            val.set_value(count);
            lr.set_choice_count(val);
        }
        policy_entry(pack_any(
            &format!("type.googleapis.com/{LEAST_REQUEST_TYPE_NAME}"),
            &lr,
        ))
    }

    #[test]
    fn convert_least_request() {
        let unset = lb_policy([least_request_entry(None)]);
        assert_eq!(
            XdsLbPolicyRegistry::global()
                .convert_to_service_config(unset.as_view())
                .unwrap(),
            vec![json!({ "least_request_experimental": {} })]
        );

        for count in [2, 5, 10, 15] {
            let lbp = lb_policy([least_request_entry(Some(count))]);
            assert_eq!(
                XdsLbPolicyRegistry::global()
                    .convert_to_service_config(lbp.as_view())
                    .unwrap(),
                vec![json!({ "least_request_experimental": { "choiceCount": count } })]
            );
        }

        for invalid in [0, 1] {
            let lbp = lb_policy([least_request_entry(Some(invalid)), round_robin_entry()]);
            let err = XdsLbPolicyRegistry::global()
                .convert_to_service_config(lbp.as_view())
                .expect_err("choice_count < 2 must fail without falling back");
            assert!(err.contains("at least 2"), "got: {err}");
        }
    }

    #[test]
    fn rejects_corrupt_least_request_without_fallback() {
        let mut any = Any::new();
        any.set_type_url(format!("type.googleapis.com/{LEAST_REQUEST_TYPE_NAME}"));
        any.set_value(&[0xffu8, 0xff, 0xff][..]);
        let lbp = lb_policy([policy_entry(any), round_robin_entry()]);
        let err = XdsLbPolicyRegistry::global()
            .convert_to_service_config(lbp.as_view())
            .unwrap_err();
        assert!(err.contains("failed to decode"), "got: {err}");
    }
}
