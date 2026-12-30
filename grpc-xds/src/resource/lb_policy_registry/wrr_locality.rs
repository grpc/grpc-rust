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

//! xDS `WrrLocality` LB policy config factory ([gRFC A52]).
//!
//! [gRFC A52]: https://github.com/grpc/proposal/blob/master/A52-xds-custom-lb-policies.md

use protobuf::Parse;
use serde_json::Map;
use serde_json::Value;
use serde_json::json;

use super::XdsLbPolicyConfigFactory;
use super::XdsLbPolicyRegistry;
use super::single_policy_entry;
use crate::generated::envoy_extensions_load_balancing_policies_wrr_locality_v3_wrr_locality_proto::WrrLocality;
use crate::load_balancing::wrr_locality::POLICY_NAME as WRR_LOCALITY_POLICY_NAME;

const WRR_LOCALITY_TYPE_NAME: &str =
    "envoy.extensions.load_balancing_policies.wrr_locality.v3.WrrLocality";

#[derive(Debug)]
pub(super) struct WrrLocalityFactory;

impl XdsLbPolicyConfigFactory for WrrLocalityFactory {
    fn name(&self) -> &'static str {
        WRR_LOCALITY_TYPE_NAME
    }

    fn convert_xds_lb_policy_config(
        &self,
        registry: &XdsLbPolicyRegistry,
        value: &[u8],
        recursion_depth: usize,
    ) -> Result<Option<Map<String, Value>>, String> {
        let wrr = WrrLocality::parse(value)
            .map_err(|e| format!("failed to decode {WRR_LOCALITY_TYPE_NAME}: {e}"))?;
        let endpoint_picking_policy = wrr.endpoint_picking_policy_opt().ok_or_else(|| {
            "WrrLocality missing required field endpoint_picking_policy".to_string()
        })?;
        let child_policy = registry
            .convert_to_service_config_recursive(endpoint_picking_policy, recursion_depth)?;
        Ok(Some(single_policy_entry(
            WRR_LOCALITY_POLICY_NAME,
            json!({ "childPolicy": child_policy }),
        )))
    }
}

#[cfg(test)]
mod tests {
    use protobuf_well_known_types::Any;
    use protobuf_well_known_types::UInt32Value;

    use super::*;
    use crate::generated::envoy_config_cluster_v3_cluster_proto::LoadBalancingPolicy;
    use crate::generated::envoy_extensions_load_balancing_policies_least_request_v3_least_request_proto::LeastRequest;
    use crate::resource::lb_policy_registry::test_utils::*;

    #[test]
    fn convert_wrr_locality_wrapping_round_robin() {
        let lbp = lb_policy([wrr_locality_entry(lb_policy([round_robin_entry()]))]);
        let result = XdsLbPolicyRegistry::global()
            .convert_to_service_config(lbp.as_view())
            .expect("wrr_locality should convert");
        assert_eq!(
            result,
            vec![json!({
                "xds_wrr_locality_experimental": {
                    "childPolicy": [{ "round_robin": {} }]
                }
            })]
        );
    }

    #[test]
    fn convert_wrr_locality_wrapping_least_request() {
        let mut lr = LeastRequest::new();
        let mut val = UInt32Value::new();
        val.set_value(4);
        lr.set_choice_count(val);
        let lr_entry = policy_entry(pack_any(
            "type.googleapis.com/envoy.extensions.load_balancing_policies.least_request.v3.LeastRequest",
            &lr,
        ));

        let lbp = lb_policy([wrr_locality_entry(lb_policy([lr_entry]))]);
        let result = XdsLbPolicyRegistry::global()
            .convert_to_service_config(lbp.as_view())
            .unwrap();
        assert_eq!(
            result,
            vec![json!({
                "xds_wrr_locality_experimental": {
                    "childPolicy": [{ "least_request_experimental": { "choiceCount": 4 } }]
                }
            })]
        );
    }

    #[test]
    fn rejects_invalid_wrr_locality_without_fallback() {
        // Corrupt wire bytes.
        let mut bad_any = Any::new();
        bad_any.set_type_url(format!("type.googleapis.com/{WRR_LOCALITY_TYPE_NAME}"));
        bad_any.set_value(&[0xffu8, 0xff, 0xff][..]);
        let lbp = lb_policy([policy_entry(bad_any), round_robin_entry()]);
        let err = XdsLbPolicyRegistry::global()
            .convert_to_service_config(lbp.as_view())
            .unwrap_err();
        assert!(err.contains("failed to decode"), "got: {err}");

        // Missing required endpoint_picking_policy.
        let wrr_missing_child = lb_policy([
            policy_entry(pack_any(
                &format!("type.googleapis.com/{WRR_LOCALITY_TYPE_NAME}"),
                &WrrLocality::new(),
            )),
            round_robin_entry(),
        ]);
        let err = XdsLbPolicyRegistry::global()
            .convert_to_service_config(wrr_missing_child.as_view())
            .unwrap_err();
        assert!(
            err.contains("missing required field endpoint_picking_policy"),
            "got: {err}"
        );

        // Empty endpoint_picking_policy does not fall back.
        let wrr_empty_child = lb_policy([
            wrr_locality_entry(LoadBalancingPolicy::new()),
            round_robin_entry(),
        ]);
        let err = XdsLbPolicyRegistry::global()
            .convert_to_service_config(wrr_empty_child.as_view())
            .unwrap_err();
        assert!(
            err.contains("no supported load balancing policy"),
            "got: {err}"
        );
    }
}
