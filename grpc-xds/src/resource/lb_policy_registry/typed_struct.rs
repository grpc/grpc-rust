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

//! xDS `TypedStruct` (`xds.type.v3.TypedStruct` and `udpa.type.v1.TypedStruct`)
//! LB policy config factories ([gRFC A52]).
//!
//! [gRFC A52]: https://github.com/grpc/proposal/blob/master/A52-xds-custom-lb-policies.md

use grpc::__unstable::client::load_balancing::GLOBAL_LB_REGISTRY;
use protobuf::Parse;
use protobuf::ProtoStr;
use protobuf_well_known_types::StructView;
use protobuf_well_known_types::ValueView;
use protobuf_well_known_types::value::KindOneof;
use serde_json::Map;
use serde_json::Number;
use serde_json::Value;

use super::XdsLbPolicyConfigFactory;
use super::XdsLbPolicyRegistry;
use super::extract_type_name;
use super::single_policy_entry;
use crate::generated::udpa_type_v1_typed_struct_proto::TypedStruct as UdpaTypedStruct;
use crate::generated::xds_type_v3_typed_struct_proto::TypedStruct as XdsTypedStruct;

/// Maximum nesting depth allowed when converting a `google.protobuf.Struct`
/// into JSON to guard against stack overflow on deeply nested inputs.
const MAX_STRUCT_DEPTH: usize = 64;

const XDS_TYPED_STRUCT_TYPE_NAME: &str = "xds.type.v3.TypedStruct";
const UDPA_TYPED_STRUCT_TYPE_NAME: &str = "udpa.type.v1.TypedStruct";

#[derive(Debug)]
pub(super) struct XdsTypedStructFactory;

impl XdsLbPolicyConfigFactory for XdsTypedStructFactory {
    fn name(&self) -> &'static str {
        XDS_TYPED_STRUCT_TYPE_NAME
    }

    fn convert_xds_lb_policy_config(
        &self,
        _registry: &XdsLbPolicyRegistry,
        value: &[u8],
        _recursion_depth: usize,
    ) -> Result<Option<Map<String, Value>>, String> {
        let typed_struct = XdsTypedStruct::parse(value)
            .map_err(|e| format!("failed to decode {XDS_TYPED_STRUCT_TYPE_NAME}: {e}"))?;
        convert_typed_struct(typed_struct.type_url(), typed_struct.value())
    }
}

#[derive(Debug)]
pub(super) struct UdpaTypedStructFactory;

impl XdsLbPolicyConfigFactory for UdpaTypedStructFactory {
    fn name(&self) -> &'static str {
        UDPA_TYPED_STRUCT_TYPE_NAME
    }

    fn convert_xds_lb_policy_config(
        &self,
        _registry: &XdsLbPolicyRegistry,
        value: &[u8],
        _recursion_depth: usize,
    ) -> Result<Option<Map<String, Value>>, String> {
        let typed_struct = UdpaTypedStruct::parse(value)
            .map_err(|e| format!("failed to decode {UDPA_TYPED_STRUCT_TYPE_NAME}: {e}"))?;
        convert_typed_struct(typed_struct.type_url(), typed_struct.value())
    }
}

/// Converts a `TypedStruct` (`xds.type.v3.TypedStruct` or
/// `udpa.type.v1.TypedStruct`) into a single-entry gRPC `LoadBalancingConfig`
/// JSON object.
///
/// Returns `Ok(None)` if the custom policy name extracted from `type_url` is
/// not registered in `GLOBAL_LB_REGISTRY` (meaning it is unsupported and should
/// be skipped).
fn convert_typed_struct(
    type_url: &ProtoStr,
    value: StructView<'_>,
) -> Result<Option<Map<String, Value>>, String> {
    let type_url = type_url
        .to_str()
        .map_err(|e| format!("TypedStruct has invalid UTF-8 in type_url: {e}"))?;
    let policy_name = extract_type_name(type_url)?;

    if GLOBAL_LB_REGISTRY.get_policy(policy_name).is_none() {
        return Ok(None);
    }

    let json_config = proto_struct_to_json(value, 0)?;
    Ok(Some(single_policy_entry(
        policy_name,
        Value::Object(json_config),
    )))
}

fn proto_struct_to_json(
    proto_struct: StructView<'_>,
    depth: usize,
) -> Result<Map<String, Value>, String> {
    if depth >= MAX_STRUCT_DEPTH {
        return Err(format!(
            "TypedStruct exceeded max nesting depth of {MAX_STRUCT_DEPTH}"
        ));
    }
    let mut map = Map::new();
    for (key, value) in proto_struct.fields().iter() {
        let key = key
            .to_str()
            .map_err(|e| format!("TypedStruct contains invalid UTF-8 key: {e}"))?
            .to_string();
        let json_val = proto_value_to_json(value, depth)?;
        map.insert(key, json_val);
    }
    Ok(map)
}

fn proto_value_to_json(value: ValueView<'_>, depth: usize) -> Result<Value, String> {
    match value.kind() {
        KindOneof::NullValue(_) => Ok(Value::Null),
        KindOneof::NumberValue(n) => Ok(Value::Number(proto_number_to_json(n)?)),
        KindOneof::StringValue(s) => Ok(Value::String(
            s.to_str()
                .map_err(|e| format!("TypedStruct contains invalid UTF-8 string value: {e}"))?
                .to_string(),
        )),
        KindOneof::BoolValue(b) => Ok(Value::Bool(b)),
        KindOneof::StructValue(s) => Ok(Value::Object(proto_struct_to_json(s, depth + 1)?)),
        KindOneof::ListValue(list) => {
            if depth + 1 >= MAX_STRUCT_DEPTH {
                return Err(format!(
                    "TypedStruct exceeded max nesting depth of {MAX_STRUCT_DEPTH}"
                ));
            }
            let mut items = Vec::with_capacity(list.values().len());
            for elem in list.values().iter() {
                items.push(proto_value_to_json(elem, depth + 1)?);
            }
            Ok(Value::Array(items))
        }
        _ => Err("TypedStruct contains google.protobuf.Value with unset kind".into()),
    }
}

fn proto_number_to_json(n: f64) -> Result<Number, String> {
    if !n.is_finite() {
        return Err(format!("TypedStruct contains non-finite number value: {n}"));
    }
    // `google.protobuf.Struct` stores every JSON number as `f64`. Preserve
    // exact integer values as integer `serde_json::Number`s so custom LB
    // policies deserializing integer fields (e.g. `u32`, `i64`) accept them,
    // while floating-point fields still accept integer JSON numbers.
    if n.fract() == 0.0 {
        if n >= 0.0 && !n.is_sign_negative() && n < 18446744073709551616.0 {
            return Ok(Number::from(n as u64));
        }
        if (-9223372036854775808.0..0.0).contains(&n) {
            return Ok(Number::from(n as i64));
        }
    }
    Number::from_f64(n).ok_or_else(|| format!("invalid JSON number value: {n}"))
}

#[cfg(test)]
mod tests {
    use protobuf_well_known_types::Any;
    use protobuf_well_known_types::ListValue;
    use protobuf_well_known_types::NullValue;
    use protobuf_well_known_types::Struct;
    use protobuf_well_known_types::Value as ProtoValue;
    use serde_json::json;

    use super::*;
    use crate::generated::envoy_config_cluster_v3_cluster_proto::load_balancing_policy::Policy;
    use crate::resource::lb_policy_registry::test_utils::*;

    fn udpa_typed_struct_entry(type_url: &str, value: Option<Struct>) -> Policy {
        let mut ts = UdpaTypedStruct::new();
        ts.set_type_url(type_url);
        if let Some(v) = value {
            ts.set_value(v);
        }
        policy_entry(pack_any(
            "type.googleapis.com/udpa.type.v1.TypedStruct",
            &ts,
        ))
    }

    fn proto_str(s: &str) -> ProtoValue {
        let mut v = ProtoValue::new();
        v.set_string_value(s);
        v
    }

    fn proto_bool(b: bool) -> ProtoValue {
        let mut v = ProtoValue::new();
        v.set_bool_value(b);
        v
    }

    fn proto_null() -> ProtoValue {
        let mut v = ProtoValue::new();
        v.set_null_value(NullValue::NullValue);
        v
    }

    #[test]
    fn convert_xds_typed_struct_all_value_types() {
        let policy_name = "test.a52.AllTypesPolicy";
        register_dummy_policy(policy_name);

        let mut inner_struct = Struct::new();
        inner_struct
            .fields_mut()
            .insert("innerKey", proto_str("innerVal"));
        inner_struct.fields_mut().insert("count", proto_num(2.0));
        let mut inner_struct_val = ProtoValue::new();
        inner_struct_val.set_struct_value(inner_struct);

        let mut list = ListValue::new();
        list.values_mut().push(proto_num(1.0));
        list.values_mut().push(proto_str("two"));
        list.values_mut().push(proto_bool(false));
        list.values_mut().push(proto_null());
        let mut elem_struct = Struct::new();
        elem_struct.fields_mut().insert("k", proto_str("v"));
        let mut elem_struct_val = ProtoValue::new();
        elem_struct_val.set_struct_value(elem_struct);
        list.values_mut().push(elem_struct_val);
        let mut list_val = ProtoValue::new();
        list_val.set_list_value(list);

        let mut s = Struct::new();
        s.fields_mut().insert("nullField", proto_null());
        s.fields_mut().insert("boolField", proto_bool(true));
        s.fields_mut().insert("intField", proto_num(42.0));
        s.fields_mut().insert("negIntField", proto_num(-7.0));
        s.fields_mut().insert("zeroField", proto_num(0.0));
        s.fields_mut().insert("floatField", proto_num(3.5));
        s.fields_mut().insert("stringField", proto_str("hello"));
        s.fields_mut().insert("nestedStruct", inner_struct_val);
        s.fields_mut().insert("listField", list_val);

        let lbp = lb_policy([xds_typed_struct_entry(
            &format!("type.googleapis.com/{policy_name}"),
            Some(s),
        )]);
        let result = XdsLbPolicyRegistry::global()
            .convert_to_service_config(lbp.as_view())
            .expect("TypedStruct should convert");

        assert_eq!(
            result,
            vec![json!({
                policy_name: {
                    "nullField": null,
                    "boolField": true,
                    "intField": 42,
                    "negIntField": -7,
                    "zeroField": 0,
                    "floatField": 3.5,
                    "stringField": "hello",
                    "nestedStruct": {
                        "innerKey": "innerVal",
                        "count": 2
                    },
                    "listField": [1, "two", false, null, { "k": "v" }]
                }
            })]
        );

        // Verify integer values deserialize into integer Rust types cleanly.
        let cfg = &result[0][policy_name];
        assert_eq!(
            serde_json::from_value::<u32>(cfg["intField"].clone()).unwrap(),
            42
        );
        assert_eq!(
            serde_json::from_value::<i64>(cfg["negIntField"].clone()).unwrap(),
            -7
        );
        assert_eq!(
            serde_json::from_value::<f64>(cfg["intField"].clone()).unwrap(),
            42.0
        );
    }

    #[test]
    fn convert_typed_struct_unset_value_and_custom_url_prefixes() {
        let policy_name = "test.a52.UrlPrefixPolicy";
        register_dummy_policy(policy_name);

        for url in [
            format!("type.googleapis.com/{policy_name}"),
            format!("custom.domain/a/b/{policy_name}"),
            format!("/{policy_name}"),
        ] {
            let lbp = lb_policy([xds_typed_struct_entry(&url, None)]);
            let result = XdsLbPolicyRegistry::global()
                .convert_to_service_config(lbp.as_view())
                .unwrap_or_else(|e| panic!("url '{url}' failed: {e}"));
            assert_eq!(result, vec![json!({ policy_name: {} })]);
        }
    }

    #[test]
    fn convert_udpa_typed_struct_and_fallback() {
        let policy_name = "test.a52.UdpaCustomPolicy";
        register_dummy_policy(policy_name);

        let mut s = Struct::new();
        s.fields_mut().insert("enabled", proto_bool(true));
        let lbp = lb_policy([udpa_typed_struct_entry(
            &format!("type.googleapis.com/{policy_name}"),
            Some(s),
        )]);
        let result = XdsLbPolicyRegistry::global()
            .convert_to_service_config(lbp.as_view())
            .expect("udpa TypedStruct should convert");
        assert_eq!(result, vec![json!({ policy_name: { "enabled": true } })]);

        // Unregistered udpa TypedStruct is skipped in favor of next supported policy.
        let fallback = lb_policy([
            udpa_typed_struct_entry("type.googleapis.com/test.a52.UnregisteredUdpaPolicy", None),
            round_robin_entry(),
        ]);
        let result = XdsLbPolicyRegistry::global()
            .convert_to_service_config(fallback.as_view())
            .expect("should fall back to round_robin");
        assert_eq!(result, vec![json!({ "round_robin": {} })]);
    }

    #[test]
    fn rejects_invalid_typed_struct_without_fallback() {
        // Corrupt wire bytes for both xds.type.v3 and udpa.type.v1 TypedStruct.
        for type_name in [XDS_TYPED_STRUCT_TYPE_NAME, UDPA_TYPED_STRUCT_TYPE_NAME] {
            let mut any = Any::new();
            any.set_type_url(format!("type.googleapis.com/{type_name}"));
            any.set_value(&[0xffu8, 0xff, 0xff][..]);
            let lbp = lb_policy([policy_entry(any), round_robin_entry()]);
            let err = XdsLbPolicyRegistry::global()
                .convert_to_service_config(lbp.as_view())
                .unwrap_err();
            assert!(
                err.contains("failed to decode"),
                "type_name='{type_name}', got: {err}"
            );
        }

        // Invalid inner TypedStruct.type_url (both xds.type.v3 and udpa.type.v1).
        for bad_url in ["", "no_slash", "type.googleapis.com/"] {
            let lbp_xds = lb_policy([xds_typed_struct_entry(bad_url, None), round_robin_entry()]);
            let err = XdsLbPolicyRegistry::global()
                .convert_to_service_config(lbp_xds.as_view())
                .unwrap_err();
            assert!(err.contains("invalid type_url"), "got: {err}");

            let lbp_udpa = lb_policy([udpa_typed_struct_entry(bad_url, None), round_robin_entry()]);
            let err = XdsLbPolicyRegistry::global()
                .convert_to_service_config(lbp_udpa.as_view())
                .unwrap_err();
            assert!(err.contains("invalid type_url"), "got: {err}");
        }
    }

    #[test]
    fn rejects_invalid_struct_values() {
        let policy_name = "test.a52.InvalidStructPolicy";
        register_dummy_policy(policy_name);

        for bad_num in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let mut s = Struct::new();
            s.fields_mut().insert("num", proto_num(bad_num));
            let lbp = lb_policy([xds_typed_struct_entry(
                &format!("type.googleapis.com/{policy_name}"),
                Some(s),
            )]);
            let err = XdsLbPolicyRegistry::global()
                .convert_to_service_config(lbp.as_view())
                .unwrap_err();
            assert!(err.contains("non-finite"), "got: {err}");
        }

        let mut s = Struct::new();
        s.fields_mut().insert("unset", ProtoValue::new());
        let lbp = lb_policy([xds_typed_struct_entry(
            &format!("type.googleapis.com/{policy_name}"),
            Some(s),
        )]);
        let err = XdsLbPolicyRegistry::global()
            .convert_to_service_config(lbp.as_view())
            .unwrap_err();
        assert!(err.contains("unset kind"), "got: {err}");
    }
}
