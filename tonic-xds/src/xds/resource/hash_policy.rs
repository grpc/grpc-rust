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

//! Validated request hash policy (gRFC A42) and request-hash computation.
//!
//! Hash policies are an RDS `RouteAction` concept: each policy examines part of
//! a request and produces a hash, and the per-request hashes are combined into
//! the value a hash-based LB policy (e.g. ring-hash) indexes its ring with. They
//! live in the routing/resource layer rather than the LB layer because the same
//! mechanism feeds any hash-based policy (Envoy uses it for both ring-hash and
//! maglev); ring-hash is currently the only consumer in gRPC.
//!
//! RDS parses plain header policies. Other specifiers
//! (including `FilterState` for `io.grpc.channel_id`) are ignored.

use envoy_types::pb::envoy::config::route::v3::route_action::{HashPolicy, hash_policy};
use http::HeaderName;
use xds_client::Error;
use xxhash_rust::xxh64::Xxh64;

/// A validated request hash policy (gRFC A42).
#[derive(Debug, Clone)]
pub(crate) enum HashPolicyConfig {
    /// Hash the value of the named request header.
    Header {
        header_name: Option<HeaderName>,
        /// Stop combining if any hash has been produced so far.
        terminal: bool,
    },
}

fn parse_header_name(name: &str) -> xds_client::Result<Option<HeaderName>> {
    if name.is_empty() {
        return Err(Error::Validation("hash_policy header_name is empty".into()));
    }
    // Binary metadata and names that cannot occur in a HeaderMap produce no
    // hash, but the policy's terminal flag still applies.
    Ok(HeaderName::from_bytes(name.as_bytes())
        .ok()
        .filter(|name| !name.as_str().ends_with("-bin")))
}

impl HashPolicyConfig {
    pub(crate) fn from_protos(policies: Vec<HashPolicy>) -> xds_client::Result<Vec<Self>> {
        let mut supported = Vec::new();
        for policy in policies {
            let Some(hash_policy::PolicySpecifier::Header(header)) = policy.policy_specifier else {
                continue;
            };
            let header_name = parse_header_name(&header.header_name)?;
            // TODO: Support header.regex_rewrite.
            if header.regex_rewrite.is_some() {
                continue;
            }
            supported.push(Self::Header {
                header_name,
                terminal: policy.terminal,
            });
        }
        Ok(supported)
    }

    /// Whether this policy is terminal.
    pub(crate) fn terminal(&self) -> bool {
        match self {
            HashPolicyConfig::Header { terminal, .. } => *terminal,
        }
    }

    /// Hash for this single policy against the request, or `None` if the policy
    /// does not match (e.g. the header is absent).
    ///
    /// All values of the header (HTTP allows repeats) are joined with `,` and
    /// hashed together via `XXH64` (seed 0, per A42 / Envoy).
    fn hash(&self, headers: &http::HeaderMap) -> Option<u64> {
        match self {
            HashPolicyConfig::Header { header_name, .. } => {
                let mut values = headers.get_all(header_name.as_ref()?).iter();
                let first = values.next()?;
                // Stream the comma-joined bytes without allocating a buffer.
                let mut hasher = Xxh64::new(0);
                hasher.update(first.as_bytes());
                for v in values {
                    hasher.update(b",");
                    hasher.update(v.as_bytes());
                }
                Some(hasher.digest())
            }
        }
    }

    /// Compute the request hash from a list of hash policies (gRFC A42).
    ///
    /// Each matching policy contributes a hash; multiple policies are combined
    /// in order using Envoy's rotate-XOR rule (`combined = rotl(combined, 1) ^
    /// new`) — the reference deterministic combination A42 documents — which
    /// preserves entropy and prevents duplicate policies from cancelling out.
    /// Per A42, once a hash has been generated a `terminal` policy stops further
    /// combination — even if that terminal policy itself produced no hash (e.g.
    /// its header is absent), matching Envoy/grpc-go. Returns `None` if no policy
    /// produced a hash, in which case the picker falls back to a random hash.
    pub(crate) fn request_hash(
        headers: &http::HeaderMap,
        policies: &[HashPolicyConfig],
    ) -> Option<u64> {
        let mut hash: Option<u64> = None;
        for policy in policies {
            if let Some(new_hash) = policy.hash(headers) {
                hash = Some(match hash {
                    Some(prev) => prev.rotate_left(1) ^ new_hash,
                    None => new_hash,
                });
            }
            // A42: a terminal policy short-circuits once *any* hash has been
            // generated, regardless of whether this policy contributed one.
            if policy.terminal() && hash.is_some() {
                break;
            }
        }
        hash
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn header_policy(name: &str, terminal: bool) -> HashPolicyConfig {
        HashPolicyConfig::Header {
            header_name: parse_header_name(name).unwrap(),
            terminal,
        }
    }

    fn headers_with(pairs: &[(&str, &str)]) -> http::HeaderMap {
        let mut h = http::HeaderMap::new();
        for (k, v) in pairs {
            h.insert(
                http::HeaderName::from_bytes(k.as_bytes()).unwrap(),
                http::HeaderValue::from_str(v).unwrap(),
            );
        }
        h
    }

    #[test]
    fn request_hash_single_header_matches_xxh64() {
        let headers = headers_with(&[("x-key", "user-42")]);
        let policies = [header_policy("x-key", false)];
        assert_eq!(
            HashPolicyConfig::request_hash(&headers, &policies),
            Some(xxhash_rust::xxh64::xxh64(b"user-42", 0)),
        );
    }

    #[test]
    fn request_hash_is_deterministic() {
        let headers = headers_with(&[("x-key", "abc")]);
        let policies = [header_policy("x-key", false)];
        assert_eq!(
            HashPolicyConfig::request_hash(&headers, &policies),
            HashPolicyConfig::request_hash(&headers, &policies),
        );
    }

    #[test]
    fn request_hash_distinct_values_differ() {
        let policies = [header_policy("x-key", false)];
        let a = HashPolicyConfig::request_hash(&headers_with(&[("x-key", "a")]), &policies);
        let b = HashPolicyConfig::request_hash(&headers_with(&[("x-key", "b")]), &policies);
        assert!(a.is_some() && b.is_some());
        assert_ne!(a, b);
    }

    #[test]
    fn request_hash_missing_header_is_none() {
        let headers = headers_with(&[("other", "v")]);
        let policies = [header_policy("x-key", false)];
        assert_eq!(HashPolicyConfig::request_hash(&headers, &policies), None);
    }

    #[test]
    fn request_hash_binary_header_value_still_hashes() {
        // A header value that isn't plain text still produces a hash rather than
        // being silently dropped.
        let value: &[u8] = &[0xFF, 0xFE];
        let mut h = http::HeaderMap::new();
        h.insert("x-key", http::HeaderValue::from_bytes(value).unwrap());
        assert_eq!(
            HashPolicyConfig::request_hash(&h, &[header_policy("x-key", false)]),
            Some(xxhash_rust::xxh64::xxh64(value, 0)),
        );
    }

    #[test]
    fn request_hash_multi_value_header_joins_with_comma() {
        // Repeated header values are joined with ',' and hashed together
        // (matches Envoy / grpc-go), not just the first value.
        let mut h = http::HeaderMap::new();
        h.append("x-key", http::HeaderValue::from_static("a"));
        h.append("x-key", http::HeaderValue::from_static("b"));
        assert_eq!(
            HashPolicyConfig::request_hash(&h, &[header_policy("x-key", false)]),
            Some(xxhash_rust::xxh64::xxh64(b"a,b", 0)),
        );
    }

    #[test]
    fn request_hash_bin_header_is_ignored() {
        // A `-bin` header is ignored even when present (A42 / A28).
        let mut h = http::HeaderMap::new();
        h.insert("x-key-bin", http::HeaderValue::from_static("present"));
        assert_eq!(
            HashPolicyConfig::request_hash(&h, &[header_policy("x-key-bin", false)]),
            None,
        );
    }

    #[test]
    fn request_hash_empty_policies_is_none() {
        let headers = headers_with(&[("x-key", "v")]);
        assert_eq!(HashPolicyConfig::request_hash(&headers, &[]), None);
    }

    #[test]
    fn request_hash_combines_two_headers_order_dependent() {
        let h = headers_with(&[("a", "1"), ("b", "2")]);
        let ab = HashPolicyConfig::request_hash(
            &h,
            &[header_policy("a", false), header_policy("b", false)],
        );
        let ba = HashPolicyConfig::request_hash(
            &h,
            &[header_policy("b", false), header_policy("a", false)],
        );
        assert!(ab.is_some() && ba.is_some());
        assert_ne!(ab, ba);
    }

    #[test]
    fn request_hash_terminal_stops_combination() {
        let h = headers_with(&[("a", "1"), ("b", "2")]);
        // With `a` terminal, `b` is never folded in, so the result equals the
        // single-policy hash of `a`.
        let terminal = HashPolicyConfig::request_hash(
            &h,
            &[header_policy("a", true), header_policy("b", false)],
        );
        let just_a = HashPolicyConfig::request_hash(&h, &[header_policy("a", false)]);
        assert_eq!(terminal, just_a);
    }

    #[test]
    fn request_hash_terminal_on_unmatched_policy_does_not_short_circuit() {
        let h = headers_with(&[("b", "2")]);
        // `a` is terminal but absent, and no hash has been generated yet → does
        // not short-circuit, so `b` still contributes.
        let result = HashPolicyConfig::request_hash(
            &h,
            &[header_policy("a", true), header_policy("b", false)],
        );
        let just_b = HashPolicyConfig::request_hash(&h, &[header_policy("b", false)]);
        assert_eq!(result, just_b);
        assert!(result.is_some());
    }

    #[test]
    fn request_hash_terminal_nonmatching_header_after_match_short_circuits() {
        let h = headers_with(&[("a", "1"), ("b-bin", "2"), ("c", "3")]);
        let just_a = HashPolicyConfig::request_hash(&h, &[header_policy("a", false)]);
        for unmatched in ["b", "B-BIN", "not a header"] {
            let result = HashPolicyConfig::request_hash(
                &h,
                &[
                    header_policy("A", false),
                    header_policy(unmatched, true),
                    header_policy("c", false),
                ],
            );
            assert_eq!(result, just_a, "{unmatched}");
        }
    }
}
