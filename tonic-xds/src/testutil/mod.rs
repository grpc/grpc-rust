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

//! Test utilities and proto definitions.

#[cfg(test)]
pub(crate) mod grpc;
pub mod proto;

#[cfg(test)]
pub(crate) fn load_balancing_policy(
    configs: impl IntoIterator<Item = envoy_types::pb::google::protobuf::Any>,
) -> envoy_types::pb::envoy::config::cluster::v3::LoadBalancingPolicy {
    use envoy_types::pb::envoy::config::cluster::v3::{
        LoadBalancingPolicy, load_balancing_policy::Policy,
    };
    use envoy_types::pb::envoy::config::core::v3::TypedExtensionConfig;

    LoadBalancingPolicy {
        policies: configs
            .into_iter()
            .map(|any| Policy {
                typed_extension_config: Some(TypedExtensionConfig {
                    name: "test-policy".into(),
                    typed_config: Some(any),
                }),
            })
            .collect(),
    }
}
