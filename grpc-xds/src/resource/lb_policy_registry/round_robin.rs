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

//! xDS `RoundRobin` LB policy config factory ([gRFC A52]).
//!
//! [gRFC A52]: https://github.com/grpc/proposal/blob/master/A52-xds-custom-lb-policies.md

use grpc::__unstable::client::load_balancing::round_robin::POLICY_NAME as ROUND_ROBIN_POLICY_NAME;
use protobuf::Parse;
use serde_json::Map;
use serde_json::Value;
use serde_json::json;

use super::XdsLbPolicyConfigFactory;
use super::XdsLbPolicyRegistry;
use super::single_policy_entry;
use crate::generated::envoy_extensions_load_balancing_policies_round_robin_v3_round_robin_proto::RoundRobin;

const ROUND_ROBIN_TYPE_NAME: &str =
    "envoy.extensions.load_balancing_policies.round_robin.v3.RoundRobin";

#[derive(Debug)]
pub(super) struct RoundRobinFactory;

impl XdsLbPolicyConfigFactory for RoundRobinFactory {
    fn name(&self) -> &'static str {
        ROUND_ROBIN_TYPE_NAME
    }

    fn convert_xds_lb_policy_config(
        &self,
        _registry: &XdsLbPolicyRegistry,
        value: &[u8],
        _recursion_depth: usize,
    ) -> Result<Option<Map<String, Value>>, String> {
        RoundRobin::parse(value)
            .map_err(|e| format!("failed to decode {ROUND_ROBIN_TYPE_NAME}: {e}"))?;
        Ok(Some(single_policy_entry(
            ROUND_ROBIN_POLICY_NAME,
            json!({}),
        )))
    }
}

#[cfg(test)]
mod tests {
    use protobuf_well_known_types::Any;

    use super::*;
    use crate::resource::lb_policy_registry::test_utils::*;

    #[test]
    fn convert_round_robin() {
        let lbp = lb_policy([round_robin_entry()]);
        let result = XdsLbPolicyRegistry::global()
            .convert_to_service_config(lbp.as_view())
            .expect("round_robin should convert");
        assert_eq!(result, vec![json!({ "round_robin": {} })]);
    }

    #[test]
    fn rejects_corrupt_round_robin_without_fallback() {
        let mut any = Any::new();
        any.set_type_url(format!("type.googleapis.com/{ROUND_ROBIN_TYPE_NAME}"));
        any.set_value(&[0xffu8, 0xff, 0xff][..]);
        let lbp = lb_policy([policy_entry(any), round_robin_entry()]);
        let err = XdsLbPolicyRegistry::global()
            .convert_to_service_config(lbp.as_view())
            .unwrap_err();
        assert!(err.contains("failed to decode"), "got: {err}");
    }
}
