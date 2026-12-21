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

//! Metadata shared by xDS resources.

use std::collections::HashMap;

use bytes::Bytes;
use envoy_types::pb::envoy::config::core::v3::Metadata;
use prost::Message;

/// A `typed_filter_metadata` entry — a `google.protobuf.Any` (a type URL plus an
/// encoded message value).
#[derive(Debug, Clone)]
pub struct TypedMetadata {
    /// Type URL identifying the message encoded in `value`.
    pub type_url: String,
    /// The encoded message; decode it according to `type_url`.
    pub value: Bytes,
}

/// Read-only view over an xDS resource's `metadata` (see
/// [`envoy.config.core.v3.Metadata`]).
///
/// Exposes both metadata maps — untyped `filter_metadata`
/// (`google.protobuf.Struct`) and typed `typed_filter_metadata`
/// (`google.protobuf.Any`) — as encoded bytes, so consumers can decode them with
/// their own prost messages.
///
/// [`envoy.config.core.v3.Metadata`]: https://www.envoyproxy.io/docs/envoy/latest/api-v3/config/core/v3/base.proto#envoy-v3-api-msg-config-core-v3-metadata
#[derive(Debug, Clone, Default)]
pub struct XdsMetadata {
    // Avoid storing two empty maps on every endpoint without metadata.
    maps: Option<Box<MetadataMaps>>,
}

#[derive(Debug, Clone)]
struct MetadataMaps {
    /// Encoded `google.protobuf.Struct` bytes, keyed by `filter_metadata` namespace.
    filter_metadata: HashMap<String, Bytes>,
    /// Typed `google.protobuf.Any` entries, keyed by `typed_filter_metadata` namespace.
    typed_filter_metadata: HashMap<String, TypedMetadata>,
}

impl XdsMetadata {
    fn from_maps(
        filter_metadata: HashMap<String, Bytes>,
        typed_filter_metadata: HashMap<String, TypedMetadata>,
    ) -> Self {
        if filter_metadata.is_empty() && typed_filter_metadata.is_empty() {
            return Self::default();
        }
        Self {
            maps: Some(Box::new(MetadataMaps {
                filter_metadata,
                typed_filter_metadata,
            })),
        }
    }

    /// Returns the encoded untyped `filter_metadata` `google.protobuf.Struct` for
    /// `namespace`, if present. Decode it with a prost message (for example a
    /// `Struct`, or a typed config proto sharing its wire format).
    #[must_use]
    pub fn filter_metadata(&self, namespace: &str) -> Option<Bytes> {
        self.maps.as_ref()?.filter_metadata.get(namespace).cloned()
    }

    /// Returns the typed `typed_filter_metadata` `google.protobuf.Any` for
    /// `namespace`, if present.
    #[must_use]
    pub fn typed_filter_metadata(&self, namespace: &str) -> Option<TypedMetadata> {
        self.maps
            .as_ref()?
            .typed_filter_metadata
            .get(namespace)
            .cloned()
    }

    /// Returns `true` when both metadata maps are empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.maps.is_none()
    }

    /// Constructs metadata directly from pre-encoded bytes for tests without
    /// a control plane.
    ///
    /// Takes already-encoded `google.protobuf.Struct` bytes so that this does
    /// not expose proto binding types to the public API surface.
    #[cfg(any(test, feature = "testutil"))]
    #[must_use]
    pub fn from_encoded(
        filter_metadata: HashMap<String, Bytes>,
        typed_filter_metadata: HashMap<String, TypedMetadata>,
    ) -> Self {
        Self::from_maps(filter_metadata, typed_filter_metadata)
    }

    /// Builds the view from an xDS `Metadata`, pre-encoding each namespace's
    /// `Struct`/`Any` to bytes.
    pub(crate) fn from_proto(metadata: Metadata) -> Self {
        let filter_metadata = metadata
            .filter_metadata
            .into_iter()
            .map(|(namespace, value)| (namespace, Bytes::from(value.encode_to_vec())))
            .collect();
        let typed_filter_metadata = metadata
            .typed_filter_metadata
            .into_iter()
            .map(|(namespace, any)| {
                (
                    namespace,
                    TypedMetadata {
                        type_url: any.type_url,
                        value: Bytes::from(any.value),
                    },
                )
            })
            .collect();
        Self::from_maps(filter_metadata, typed_filter_metadata)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn omitted_and_empty_metadata_have_no_namespaces() {
        for metadata in [
            XdsMetadata::default(),
            XdsMetadata::from_proto(Metadata::default()),
            XdsMetadata::from_encoded(HashMap::new(), HashMap::new()),
        ] {
            assert!(metadata.is_empty());
            assert!(metadata.filter_metadata("example").is_none());
            assert!(metadata.typed_filter_metadata("example").is_none());
        }
    }

    #[test]
    fn a_namespace_with_an_empty_payload_is_preserved() {
        let untyped = XdsMetadata::from_proto(Metadata {
            filter_metadata: [("example".into(), Default::default())].into(),
            ..Default::default()
        });
        assert!(!untyped.is_empty());
        assert_eq!(untyped.filter_metadata("example"), Some(Bytes::new()));

        let type_url = "type.googleapis.com/google.protobuf.Empty";
        let entry = TypedMetadata {
            type_url: type_url.into(),
            value: Bytes::new(),
        };
        let typed = XdsMetadata::from_encoded(HashMap::new(), [("example".into(), entry)].into());
        assert!(!typed.is_empty());
        assert_eq!(
            typed.typed_filter_metadata("example").unwrap().type_url,
            type_url
        );
    }
}
