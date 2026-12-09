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

//! RLS request key construction.
//!
//! The `grpcKeybuilders` section of the RLS `routeLookupConfig` describes, per
//! gRPC service or method, how to build the key map sent to the Route Lookup
//! Service for an RPC. [`KeyBuilderMap`] validates that configuration and maps
//! request paths to key builders. [`KeyBuilderMap::build_key_map`] builds the
//! keys for a single RPC from its path, request metadata, and the channel's
//! host.
//!
//! The data cache is keyed by these keys. [`CacheKey`] is the owned form that
//! the cache stores, and [`CacheKeyRef`] lets the cache be looked up with the
//! borrowed [`KeyMap`] of an RPC, so a lookup doesn't allocate.

use std::borrow::Borrow;
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::collections::HashMap;
use std::collections::btree_map;
use std::collections::hash_map;
use std::fmt::Display;
use std::hash::Hash;
use std::hash::Hasher;
use std::slice;

use grpc::metadata::AsciiMetadataKey;
use grpc::metadata::MetadataMap;
use serde::Deserialize;
use serde::Deserializer;

/// JSON form of `grpc.lookup.v1.GrpcKeyBuilder`.
///
/// Holds unvalidated config, so it is private to this module: other modules
/// only see the validated [`KeyBuilderMap`]. Fields default when absent so
/// that missing fields are reported by [`KeyBuilderMap::new`] validation with
/// a descriptive error.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct KeyBuilderSerde {
    /// The gRPC services and methods this key builder applies to.
    #[serde(default)]
    names: Vec<NameSerde>,
    /// Keys whose values are extracted from request headers.
    #[serde(default)]
    headers: Vec<NameMatcherSerde>,
    /// Keys whose values are the host, service, or method of the request.
    #[serde(default)]
    extra_keys: ExtraKeysSerde,
    /// Keys with fixed values. Ordered by key so that the first error reported
    /// for them is deterministic.
    #[serde(default)]
    constant_keys: BTreeMap<String, String>,
}

/// JSON form of `grpc.lookup.v1.GrpcKeyBuilder.Name`.
#[derive(Debug, Deserialize)]
struct NameSerde {
    /// The fully qualified service name, including the proto package.
    #[serde(default)]
    service: String,
    /// The method name. Empty matches every method of `service`.
    #[serde(default)]
    method: String,
}

/// JSON form of `grpc.lookup.v1.NameMatcher`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct NameMatcherSerde {
    /// The name of the key in the RLS key map.
    #[serde(default)]
    key: String,
    /// Header names that can supply the value, tried in order.
    #[serde(default)]
    names: Vec<String>,
    /// Not supported for gRPC; must not be set.
    #[serde(default)]
    required_match: bool,
}

/// JSON form of `grpc.lookup.v1.GrpcKeyBuilder.ExtraKeys`.
#[derive(Debug, Default, Deserialize)]
struct ExtraKeysSerde {
    /// Key name for the channel's target authority.
    host: Option<String>,
    /// Key name for the service portion of the request path.
    service: Option<String>,
    /// Key name for the method portion of the request path.
    method: Option<String>,
}

/// The key builders of an RLS config. Each RPC uses the one configured for
/// its method, or else the one configured for every method of its service.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct KeyBuilderMap {
    builders: HashMap<Box<str>, KeyBuilder>,
}

/// A validated [`KeyBuilderSerde`].
#[derive(Debug, Clone, PartialEq, Eq)]
struct KeyBuilder {
    /// Header, constant, and extra keys in a single list, sorted by key name
    /// once at config time. [`KeyBuilderMap::build_key_map`] walks this list
    /// in order, so the [`KeyMap`] it returns is already sorted and no sort is
    /// needed on each RPC.
    ///
    /// The order matters because key builders that declare the same keys in
    /// different orders must produce equal key maps for RPCs with equal
    /// values.
    entries: Box<[KeyEntry]>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct KeyEntry {
    key: Box<str>,
    source: KeySource,
}

/// Where the value of a key comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
enum KeySource {
    /// The first present header among these names, with repeated values joined
    /// by ",". The key is omitted if none is present.
    ///
    /// The names are parsed once at config time, so looking them up for an RPC
    /// doesn't validate or copy them. A config with a name that isn't an ASCII
    /// metadata key, such as a `-bin` name, is rejected.
    Header(Box<[AsciiMetadataKey]>),
    /// A fixed value from `constantKeys`.
    Constant(Box<str>),
    /// The channel's target authority (`extraKeys.host`).
    Host,
    /// The service portion of the request path (`extraKeys.service`).
    Service,
    /// The method portion of the request path (`extraKeys.method`).
    Method,
}

/// RLS request keys for a single RPC.
///
/// Two key maps are equal when they hold the same keys and values, whichever
/// key builders produced them.
///
/// Borrows from the config, request path, host, and metadata it was built
/// from.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct KeyMap<'a> {
    /// Sorted by key, which is what makes maps with the same keys and values
    /// equal.
    ///
    /// Values are a `Cow` because a repeated header is joined with "," into a
    /// new string that can't be borrowed. All other values are borrowed.
    key_values: Vec<(&'a str, Cow<'a, str>)>,
}

impl KeyMap<'_> {
    /// Returns the key/value pairs, sorted by key.
    pub(crate) fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.key_values
            .iter()
            .map(|(key, value)| (*key, value.as_ref()))
    }

    /// Copies the keys into an owned [`CacheKey`].
    ///
    /// Only tests call this until the RLS LB policy is implemented. The policy
    /// will call it when it records an RLS response or failure for an RPC's
    /// keys, because the data cache stores owned keys (`DataCache`'s
    /// `update_success` and `update_failure` take a `CacheKey`). Lookups don't
    /// need it; they use the borrowed `KeyMap` through [`CacheKeyRef`].
    pub(crate) fn to_cache_key(&self) -> CacheKey {
        CacheKey {
            key_values: self
                .iter()
                .map(|(key, value)| (key.into(), value.into()))
                .collect(),
        }
    }
}

/// Owned RLS request keys, sorted by key: the key type of the data cache.
///
/// A [`KeyMap`] borrows from the RPC it was built for, so the cache can't
/// store it. It is copied into a `CacheKey` only when an entry is inserted.
/// Lookups pass the `KeyMap` itself, as a [`CacheKeyRef`], so they don't
/// allocate.
#[derive(Debug, Clone)]
pub(crate) struct CacheKey {
    key_values: Box<[(Box<str>, Box<str>)]>,
}

impl CacheKey {
    /// Returns the bytes this key holds on the heap: the slice of key/value
    /// pairs plus the contents of each key and value.
    pub(crate) fn heap_size(&self) -> usize {
        let contents: usize = self
            .key_values
            .iter()
            .map(|(key, value)| key.len() + value.len())
            .sum();
        size_of_val(&*self.key_values) + contents
    }
}

/// The contents of a cache key, borrowed. Implemented by the owned
/// [`CacheKey`] and by the borrowed [`KeyMap`].
///
/// This is what makes lookups with a `KeyMap` possible. A map can be looked
/// up with any type that its key type can be borrowed as (see [`Borrow`]).
/// `CacheKey` implements `Borrow<dyn CacheKeyRef>`, so a map keyed by
/// `CacheKey` can be looked up with a `&dyn CacheKeyRef`, and a `&KeyMap`
/// converts to one.
///
/// A lookup only finds the entry if the `dyn CacheKeyRef` hashes and compares
/// exactly like the `CacheKey` with the same contents. Both therefore use
/// [`hash_key_values`] and [`key_values_eq`].
pub(crate) trait CacheKeyRef {
    /// Returns the key/value pairs, sorted by key.
    ///
    /// Hashing or comparing a `dyn CacheKeyRef` makes this one dynamically
    /// dispatched call and then reads the pairs directly.
    fn key_values(&self) -> KeyValues<'_>;
}

/// The key/value pairs of a [`CacheKeyRef`], in either owned or borrowed form.
///
/// [`KeyMap`] and [`CacheKey`] store their pairs as different types. This
/// holds a slice of either, so the code that hashes and compares keys can read
/// both the same way.
#[derive(Debug, Clone, Copy)]
pub(crate) enum KeyValues<'a> {
    /// The key/value pairs of a [`KeyMap`].
    Borrowed(&'a [(&'a str, Cow<'a, str>)]),
    /// The key/value pairs of a [`CacheKey`].
    Owned(&'a [(Box<str>, Box<str>)]),
}

impl<'a> KeyValues<'a> {
    fn len(self) -> usize {
        match self {
            KeyValues::Borrowed(key_values) => key_values.len(),
            KeyValues::Owned(key_values) => key_values.len(),
        }
    }

    fn iter(self) -> KeyValuesIter<'a> {
        match self {
            KeyValues::Borrowed(key_values) => KeyValuesIter::Borrowed(key_values.iter()),
            KeyValues::Owned(key_values) => KeyValuesIter::Owned(key_values.iter()),
        }
    }
}

/// Iterates over [`KeyValues`] as `(&str, &str)` pairs, whichever form they
/// are in. It is its own type because the two forms have different slice
/// iterators.
enum KeyValuesIter<'a> {
    Borrowed(slice::Iter<'a, (&'a str, Cow<'a, str>)>),
    Owned(slice::Iter<'a, (Box<str>, Box<str>)>),
}

impl<'a> Iterator for KeyValuesIter<'a> {
    type Item = (&'a str, &'a str);

    fn next(&mut self) -> Option<Self::Item> {
        match self {
            KeyValuesIter::Borrowed(iter) => iter.next().map(|(key, value)| (*key, value.as_ref())),
            KeyValuesIter::Owned(iter) => iter.next().map(|(key, value)| (&**key, &**value)),
        }
    }
}

/// Hashes key/value pairs. Both [`CacheKey`] and `dyn CacheKeyRef` hash
/// through this, so a `CacheKey` and an equal `KeyMap` have equal hashes.
fn hash_key_values<H: Hasher>(key_values: KeyValues<'_>, state: &mut H) {
    state.write_usize(key_values.len());
    for (key, value) in key_values.iter() {
        key.hash(state);
        value.hash(state);
    }
}

/// Compares key/value pairs. Both [`CacheKey`] and `dyn CacheKeyRef` compare
/// through this, for the same reason as [`hash_key_values`].
fn key_values_eq(a: KeyValues<'_>, b: KeyValues<'_>) -> bool {
    a.len() == b.len() && a.iter().eq(b.iter())
}

// Hashing and equality for the borrowed form: what a map applies to the lookup
// key.
impl Hash for dyn CacheKeyRef + '_ {
    fn hash<H: Hasher>(&self, state: &mut H) {
        hash_key_values(self.key_values(), state);
    }
}

impl PartialEq for dyn CacheKeyRef + '_ {
    fn eq(&self, other: &Self) -> bool {
        key_values_eq(self.key_values(), other.key_values())
    }
}

impl Eq for dyn CacheKeyRef + '_ {}

impl CacheKeyRef for KeyMap<'_> {
    fn key_values(&self) -> KeyValues<'_> {
        KeyValues::Borrowed(&self.key_values)
    }
}

impl CacheKeyRef for CacheKey {
    fn key_values(&self) -> KeyValues<'_> {
        KeyValues::Owned(&self.key_values)
    }
}

// Lets a map keyed by `CacheKey` take a `&dyn CacheKeyRef` as the lookup key.
// `Borrow` requires the owned and borrowed forms to hash and compare
// identically, so `Hash` and `Eq` for `CacheKey` are written with the shared
// helpers below rather than derived.
impl<'a> Borrow<dyn CacheKeyRef + 'a> for CacheKey {
    fn borrow(&self) -> &(dyn CacheKeyRef + 'a) {
        self
    }
}

impl Hash for CacheKey {
    fn hash<H: Hasher>(&self, state: &mut H) {
        hash_key_values(self.key_values(), state);
    }
}

impl PartialEq for CacheKey {
    fn eq(&self, other: &Self) -> bool {
        key_values_eq(self.key_values(), other.key_values())
    }
}

impl Eq for CacheKey {}

impl<'de> Deserialize<'de> for KeyBuilderMap {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let key_builders = Vec::<KeyBuilderSerde>::deserialize(deserializer)?;
        Self::new(key_builders).map_err(serde::de::Error::custom)
    }
}

impl KeyBuilderMap {
    /// Validates `key_builders`.
    ///
    /// Returns a description of the first invalid field on failure, e.g.
    /// `grpcKeybuilders[1].headers[0].key: must be non-empty`.
    fn new(key_builders: Vec<KeyBuilderSerde>) -> Result<Self, String> {
        if key_builders.is_empty() {
            return Err("grpcKeybuilders: must be non-empty".to_string());
        }
        let mut builders = HashMap::new();
        for (index, key_builder) in key_builders.into_iter().enumerate() {
            // Errors below this point are relative to the key builder, so its
            // location is added once, here.
            Self::add_key_builder(&mut builders, key_builder)
                .map_err(|err| format!("grpcKeybuilders[{index}]{err}"))?;
        }
        Ok(Self { builders })
    }

    /// Validates `key_builder` and adds it to `builders` under each of its
    /// names.
    ///
    /// Returns an error relative to the key builder on failure, e.g.
    /// `.headers[0].key: must be non-empty`.
    fn add_key_builder(
        builders: &mut HashMap<Box<str>, KeyBuilder>,
        key_builder: KeyBuilderSerde,
    ) -> Result<(), String> {
        let KeyBuilderSerde {
            names,
            headers,
            extra_keys,
            constant_keys,
        } = key_builder;

        if names.is_empty() {
            return Err(".names: must be non-empty".to_string());
        }
        for (name_index, name) in names.iter().enumerate() {
            if name.service.is_empty() {
                return Err(format!(".names[{name_index}].service: must be non-empty"));
            }
            if name.method.contains('/') {
                return Err(format!(".names[{name_index}].method: must not contain '/'"));
            }
        }

        let parsed = KeyBuilder::new(headers, extra_keys, constant_keys)?;

        for (name_index, name) in names.iter().enumerate() {
            let path: Box<str> = format!("/{}/{}", name.service, name.method).into();
            match builders.entry(path) {
                hash_map::Entry::Occupied(entry) => {
                    let path = entry.key();
                    return Err(format!(
                        ".names[{name_index}]: duplicate entry for \"{path}\""
                    ));
                }
                hash_map::Entry::Vacant(entry) => {
                    entry.insert(parsed.clone());
                }
            }
        }
        Ok(())
    }

    /// Builds the RLS keys for an RPC to `path` (`/service/method`) with
    /// request `metadata`, on a channel whose target authority is `host`.
    ///
    /// Uses the key builder configured for the method, or else the one
    /// configured for every method of its service. Returns an empty map when
    /// there is neither.
    pub(crate) fn build_key_map<'a>(
        &'a self,
        path: &'a str,
        metadata: &'a MetadataMap,
        host: &'a str,
    ) -> KeyMap<'a> {
        let Some(last_slash) = path.rfind('/') else {
            return KeyMap::default();
        };
        let Some(builder) = self
            .builders
            .get(path)
            .or_else(|| self.builders.get(&path[..=last_slash]))
        else {
            return KeyMap::default();
        };
        let service = path[..last_slash]
            .strip_prefix('/')
            .unwrap_or(&path[..last_slash]);
        let method = &path[last_slash + 1..];

        // `builder.entries` was sorted by key when the config was parsed, and
        // its keys are unique, so pushing them in order keeps the result sorted
        // without sorting on each RPC.
        let mut key_values = Vec::with_capacity(builder.entries.len());
        for entry in &builder.entries {
            let value = match &entry.source {
                KeySource::Header(names) => {
                    let Some(value) = names.iter().find_map(|name| header_value(metadata, name))
                    else {
                        continue;
                    };
                    value
                }
                KeySource::Constant(value) => Cow::Borrowed(&**value),
                KeySource::Host => Cow::Borrowed(host),
                KeySource::Service => Cow::Borrowed(service),
                KeySource::Method => Cow::Borrowed(method),
            };
            key_values.push((&*entry.key, value));
        }
        KeyMap { key_values }
    }
}

impl KeyBuilder {
    /// Validates the keys of a key builder.
    ///
    /// Returns an error relative to the key builder on failure, e.g.
    /// `.headers[0].key: must be non-empty`.
    fn new(
        headers: Vec<NameMatcherSerde>,
        extra_keys: ExtraKeysSerde,
        constant_keys: BTreeMap<String, String>,
    ) -> Result<Self, String> {
        // A `BTreeMap` both detects a key that is used twice and yields the
        // keys sorted, so `build_key_map` never has to sort on each RPC.
        let mut sources = BTreeMap::new();

        for (header_index, header) in headers.into_iter().enumerate() {
            let NameMatcherSerde {
                key,
                names,
                required_match,
            } = header;
            if key.is_empty() {
                return Err(format!(".headers[{header_index}].key: must be non-empty"));
            }
            if names.is_empty() {
                return Err(format!(".headers[{header_index}].names: must be non-empty"));
            }
            if let Some(name_index) = names.iter().position(String::is_empty) {
                return Err(format!(
                    ".headers[{header_index}].names[{name_index}]: must be non-empty"
                ));
            }
            // A name that isn't an ASCII metadata key (it is malformed or ends
            // in "-bin") could never match a request header, so it is rejected
            // rather than silently ignored. `from_bytes` lowercases the name,
            // as request metadata keys always are.
            let names = names
                .iter()
                .enumerate()
                .map(|(name_index, name)| {
                    AsciiMetadataKey::from_bytes(name.as_bytes()).map_err(|_| {
                        format!(
                            ".headers[{header_index}].names[{name_index}]: must be a valid ASCII header name"
                        )
                    })
                })
                .collect::<Result<Box<[_]>, _>>()?;
            if required_match {
                return Err(format!(
                    ".headers[{header_index}].requiredMatch: must not be set"
                ));
            }
            insert_unique(
                &mut sources,
                format_args!(".headers[{header_index}].key"),
                &key,
                KeySource::Header(names),
            )?;
        }

        for (key, value) in constant_keys {
            if key.is_empty() {
                return Err(".constantKeys[\"\"]: key must be non-empty".to_string());
            }
            insert_unique(
                &mut sources,
                format_args!(".constantKeys[\"{key}\"]"),
                &key,
                KeySource::Constant(value.into_boxed_str()),
            )?;
        }

        let ExtraKeysSerde {
            host,
            service,
            method,
        } = extra_keys;
        for (name, key, source) in [
            ("host", host, KeySource::Host),
            ("service", service, KeySource::Service),
            ("method", method, KeySource::Method),
        ] {
            let Some(key) = key else {
                continue;
            };
            if key.is_empty() {
                return Err(format!(".extraKeys.{name}: must be non-empty if set"));
            }
            insert_unique(
                &mut sources,
                format_args!(".extraKeys.{name}"),
                &key,
                source,
            )?;
        }

        Ok(Self {
            entries: sources
                .into_iter()
                .map(|(key, source)| KeyEntry { key, source })
                .collect(),
        })
    }
}

/// Records that `key` gets its value from `source`.
///
/// Fails if `key` is already used by the key builder. `field` is the config
/// field that names the key, for the error.
fn insert_unique(
    sources: &mut BTreeMap<Box<str>, KeySource>,
    field: impl Display,
    key: &str,
    source: KeySource,
) -> Result<(), String> {
    match sources.entry(key.into()) {
        btree_map::Entry::Occupied(_) => Err(format!("{field}: duplicate key \"{key}\"")),
        btree_map::Entry::Vacant(entry) => {
            entry.insert(source);
            Ok(())
        }
    }
}

/// Returns the value of the header `name` in `metadata`, with repeated values
/// joined by ",", or `None` if it is absent.
fn header_value<'a>(metadata: &'a MetadataMap, name: &AsciiMetadataKey) -> Option<Cow<'a, str>> {
    let mut values = metadata.get_all(name).into_iter();
    let first = values.next()?.to_str();
    let Some(second) = values.next() else {
        return Some(Cow::Borrowed(first));
    };
    let mut joined = String::from(first);
    for value in std::iter::once(second).chain(values) {
        joined.push(',');
        joined.push_str(value.to_str());
    }
    Some(Cow::Owned(joined))
}

#[cfg(test)]
mod tests {
    use std::hash::BuildHasher;
    use std::hash::RandomState;

    use grpc::metadata::MetadataValue;
    use serde_json::json;

    use super::*;

    /// Deserializes a `grpcKeybuilders` JSON list into a validated
    /// [`KeyBuilderMap`], the same way the LB policy config will.
    fn parse(value: serde_json::Value) -> Result<KeyBuilderMap, String> {
        serde_json::from_value(value).map_err(|err| err.to_string())
    }

    /// Builds request metadata from ascii key/value pairs, in order.
    fn metadata_from(pairs: &[(&'static str, &'static str)]) -> MetadataMap {
        let mut metadata = MetadataMap::new();
        for &(key, value) in pairs {
            metadata.append(key, MetadataValue::from_static(value));
        }
        metadata
    }

    /// The key builders used by the lookup and key-building tests.
    fn test_key_builder_map() -> KeyBuilderMap {
        parse(json!([
            {
                "names": [{ "service": "gFoo" }],
                "headers": [
                    { "key": "k1", "names": ["n1"] },
                    { "key": "k2", "names": ["n1"] },
                ],
                "extraKeys": { "host": "host", "service": "service", "method": "method" },
                "constantKeys": { "const-key-1": "const-val-1", "const-key-2": "const-val-2" },
            },
            {
                "names": [{ "service": "gBar", "method": "method1" }, { "service": "gFoobar" }],
                "headers": [{ "key": "k1", "names": ["n1", "n2"] }],
            },
        ]))
        .expect("valid key builders")
    }

    /// Returns key builders that give every RPC to service `s` exactly the
    /// keys and values in `pairs`, as constant keys.
    fn constant_key_builder_map(pairs: &[(&str, &str)]) -> KeyBuilderMap {
        let constant_keys: serde_json::Map<String, serde_json::Value> = pairs
            .iter()
            .map(|&(key, value)| (key.to_string(), value.into()))
            .collect();
        parse(json!([{
            "names": [{ "service": "s" }],
            "constantKeys": constant_keys,
        }]))
        .expect("valid key builders")
    }

    /// Returns the cache key whose keys and values are `pairs`.
    fn cache_key_from(pairs: &[(&str, &str)]) -> CacheKey {
        let map = constant_key_builder_map(pairs);
        let metadata = MetadataMap::new();
        map.build_key_map("/s/m", &metadata, "dummy-host")
            .to_cache_key()
    }

    #[test]
    fn build_key_map_sorts_keys_across_sources() {
        let map = parse(json!([{
            "names": [{ "service": "s" }],
            "headers": [{ "key": "z", "names": ["h"] }],
            "extraKeys": { "host": "m" },
            "constantKeys": { "a": "v" },
        }]))
        .unwrap();
        let metadata = metadata_from(&[("h", "hv")]);
        let key_map = map.build_key_map("/s/m", &metadata, "dummy-host");
        assert_eq!(
            key_map.iter().collect::<Vec<_>>(),
            [("a", "v"), ("m", "dummy-host"), ("z", "hv")]
        );
    }

    #[test]
    fn build_key_map_is_equal_across_key_builders() {
        // Both key builders produce the same keys, declared in different
        // orders.
        let map = parse(json!([
            {
                "names": [{ "service": "a" }],
                "headers": [
                    { "key": "k2", "names": ["h2"] },
                    { "key": "k1", "names": ["h1"] },
                ],
            },
            {
                "names": [{ "service": "b" }],
                "headers": [
                    { "key": "k1", "names": ["h1"] },
                    { "key": "k2", "names": ["h2"] },
                ],
            },
        ]))
        .unwrap();
        let metadata = metadata_from(&[("h1", "v1"), ("h2", "v2")]);
        assert_eq!(
            map.build_key_map("/a/m", &metadata, "dummy-host"),
            map.build_key_map("/b/m", &metadata, "dummy-host")
        );
    }

    #[test]
    fn new_accepts_required_match_false() {
        let result = parse(json!([{
            "names": [{ "service": "s" }],
            "headers": [{ "key": "k", "names": ["h"], "requiredMatch": false }],
        }]));
        assert!(result.is_ok(), "{result:?}");
    }

    #[test]
    fn new_ignores_unknown_fields() {
        let map = parse(json!([{
            "names": [{ "service": "s", "unknownField": 1 }],
            "headers": [{ "key": "k", "names": ["h"], "unknownField": true }],
            "extraKeys": { "host": "host", "unknownField": "x" },
            "constantKeys": { "c": "v" },
            "unknownField": { "nested": [] },
        }]))
        .unwrap();
        let metadata = metadata_from(&[("h", "hv")]);
        let key_map = map.build_key_map("/s/m", &metadata, "dummy-host");
        assert_eq!(
            key_map.iter().collect::<Vec<_>>(),
            [("c", "v"), ("host", "dummy-host"), ("k", "hv")]
        );
    }

    #[test]
    fn new_treats_empty_method_as_wildcard() {
        let map = parse(json!([{
            "names": [{ "service": "s", "method": "" }],
            "constantKeys": { "c": "v" },
        }]))
        .unwrap();
        let metadata = MetadataMap::new();
        let key_map = map.build_key_map("/s/anyMethod", &metadata, "host");
        assert_eq!(key_map.iter().collect::<Vec<_>>(), [("c", "v")]);
    }

    #[test]
    fn new_rejects_invalid_config() {
        struct TestCase {
            name: &'static str,
            key_builders: serde_json::Value,
            want_err: &'static str,
        }

        let cases = [
            TestCase {
                name: "no_key_builders",
                key_builders: json!([]),
                want_err: "grpcKeybuilders: must be non-empty",
            },
            TestCase {
                name: "no_names",
                key_builders: json!([{}]),
                want_err: "grpcKeybuilders[0].names: must be non-empty",
            },
            TestCase {
                name: "empty_service",
                key_builders: json!([{ "names": [{ "service": "s" }, { "method": "m" }] }]),
                want_err: "grpcKeybuilders[0].names[1].service: must be non-empty",
            },
            TestCase {
                name: "slash_in_method",
                key_builders: json!([{ "names": [{ "service": "s", "method": "m/x" }] }]),
                want_err: "grpcKeybuilders[0].names[0].method: must not contain '/'",
            },
            TestCase {
                name: "duplicate_path_across_key_builders",
                key_builders: json!([
                    { "names": [{ "service": "s" }] },
                    { "names": [{ "service": "t" }, { "service": "s" }] },
                ]),
                want_err: "grpcKeybuilders[1].names[1]: duplicate entry for \"/s/\"",
            },
            TestCase {
                name: "duplicate_path_in_key_builder",
                key_builders: json!([{
                    "names": [{ "service": "s", "method": "m" }, { "service": "s", "method": "m" }],
                }]),
                want_err: "grpcKeybuilders[0].names[1]: duplicate entry for \"/s/m\"",
            },
            // A missing method and an empty method are the same wildcard.
            TestCase {
                name: "duplicate_path_missing_and_empty_method",
                key_builders: json!([{
                    "names": [{ "service": "s" }, { "service": "s", "method": "" }],
                }]),
                want_err: "grpcKeybuilders[0].names[1]: duplicate entry for \"/s/\"",
            },
            TestCase {
                name: "header_without_key",
                key_builders: json!([{
                    "names": [{ "service": "s" }],
                    "headers": [{ "names": ["h"] }],
                }]),
                want_err: "grpcKeybuilders[0].headers[0].key: must be non-empty",
            },
            TestCase {
                name: "header_without_names",
                key_builders: json!([{
                    "names": [{ "service": "s" }],
                    "headers": [{ "key": "k" }],
                }]),
                want_err: "grpcKeybuilders[0].headers[0].names: must be non-empty",
            },
            TestCase {
                name: "header_with_empty_name",
                key_builders: json!([{
                    "names": [{ "service": "s" }],
                    "headers": [{ "key": "k", "names": ["h", ""] }],
                }]),
                want_err: "grpcKeybuilders[0].headers[0].names[1]: must be non-empty",
            },
            TestCase {
                name: "header_with_binary_name",
                key_builders: json!([{
                    "names": [{ "service": "s" }],
                    "headers": [{ "key": "k", "names": ["h", "x-trace-bin"] }],
                }]),
                want_err: "grpcKeybuilders[0].headers[0].names[1]: must be a valid ASCII header name",
            },
            TestCase {
                name: "header_with_malformed_name",
                key_builders: json!([{
                    "names": [{ "service": "s" }],
                    "headers": [{ "key": "k", "names": ["not a header", "h"] }],
                }]),
                want_err: "grpcKeybuilders[0].headers[0].names[0]: must be a valid ASCII header name",
            },
            TestCase {
                name: "header_with_required_match",
                key_builders: json!([{
                    "names": [{ "service": "s" }],
                    "headers": [{ "key": "k", "names": ["h"], "requiredMatch": true }],
                }]),
                want_err: "grpcKeybuilders[0].headers[0].requiredMatch: must not be set",
            },
            TestCase {
                name: "empty_constant_key",
                key_builders: json!([{
                    "names": [{ "service": "s" }],
                    "constantKeys": { "": "v" },
                }]),
                want_err: "grpcKeybuilders[0].constantKeys[\"\"]: key must be non-empty",
            },
            TestCase {
                name: "empty_extra_key",
                key_builders: json!([{
                    "names": [{ "service": "s" }],
                    "extraKeys": { "host": "" },
                }]),
                want_err: "grpcKeybuilders[0].extraKeys.host: must be non-empty if set",
            },
            TestCase {
                name: "duplicate_key_across_headers",
                key_builders: json!([{
                    "names": [{ "service": "s" }],
                    "headers": [{ "key": "k", "names": ["h1"] }, { "key": "k", "names": ["h2"] }],
                }]),
                want_err: "grpcKeybuilders[0].headers[1].key: duplicate key \"k\"",
            },
            TestCase {
                name: "duplicate_key_across_header_and_constant",
                key_builders: json!([{
                    "names": [{ "service": "s" }],
                    "headers": [{ "key": "k", "names": ["h"] }],
                    "constantKeys": { "k": "v" },
                }]),
                want_err: "grpcKeybuilders[0].constantKeys[\"k\"]: duplicate key \"k\"",
            },
            TestCase {
                name: "duplicate_key_across_header_and_extra",
                key_builders: json!([{
                    "names": [{ "service": "s" }],
                    "headers": [{ "key": "k", "names": ["h"] }],
                    "extraKeys": { "method": "k" },
                }]),
                want_err: "grpcKeybuilders[0].extraKeys.method: duplicate key \"k\"",
            },
            TestCase {
                name: "duplicate_key_across_constant_and_extra",
                key_builders: json!([{
                    "names": [{ "service": "s" }],
                    "constantKeys": { "host": "v" },
                    "extraKeys": { "host": "host" },
                }]),
                want_err: "grpcKeybuilders[0].extraKeys.host: duplicate key \"host\"",
            },
            TestCase {
                name: "duplicate_key_across_extras",
                key_builders: json!([{
                    "names": [{ "service": "s" }],
                    "extraKeys": { "host": "k", "service": "k" },
                }]),
                want_err: "grpcKeybuilders[0].extraKeys.service: duplicate key \"k\"",
            },
        ];

        for case in cases {
            let got = parse(case.key_builders);
            assert_eq!(got, Err(case.want_err.to_string()), "case {}", case.name);
        }
    }

    #[test]
    fn build_key_map_cases() {
        struct TestCase {
            name: &'static str,
            path: &'static str,
            metadata: &'static [(&'static str, &'static str)],
            want: &'static [(&'static str, &'static str)],
        }

        let cases = [
            TestCase {
                name: "service_not_found",
                path: "/notFoundService/method",
                metadata: &[("n1", "v1"), ("n2", "v2")],
                want: &[],
            },
            TestCase {
                name: "method_not_found",
                path: "/gBar/notFoundMethod",
                metadata: &[("n1", "v1"), ("n2", "v2")],
                want: &[],
            },
            TestCase {
                name: "exact_match_no_matching_header",
                path: "/gBar/method1",
                metadata: &[("not-matching", "v1")],
                want: &[],
            },
            TestCase {
                name: "exact_match_single_header",
                path: "/gBar/method1",
                metadata: &[("n1", "v1")],
                want: &[("k1", "v1")],
            },
            // The first header *name* in the config wins, regardless of the
            // order of the request metadata.
            TestCase {
                name: "exact_match_first_matching_name",
                path: "/gBar/method1",
                metadata: &[("n2", "v2"), ("n1", "v1")],
                want: &[("k1", "v1")],
            },
            TestCase {
                name: "wildcard_match_no_matching_header",
                path: "/gFoobar/method1",
                metadata: &[("not-matching", "v1")],
                want: &[],
            },
            TestCase {
                name: "wildcard_match_single_header",
                path: "/gFoobar/method1",
                metadata: &[("n1", "v1")],
                want: &[("k1", "v1")],
            },
            TestCase {
                name: "wildcard_match_first_matching_name",
                path: "/gFoobar/method1",
                metadata: &[("n2", "v2"), ("n1", "v1")],
                want: &[("k1", "v1")],
            },
            TestCase {
                name: "fallback_header_name",
                path: "/gFoobar/method1",
                metadata: &[("n2", "v2")],
                want: &[("k1", "v2")],
            },
            TestCase {
                name: "all_key_sources",
                path: "/gFoo/method1",
                metadata: &[("n2", "v2"), ("n1", "v1")],
                want: &[
                    ("const-key-1", "const-val-1"),
                    ("const-key-2", "const-val-2"),
                    ("host", "dummy-host"),
                    ("k1", "v1"),
                    ("k2", "v1"),
                    ("method", "method1"),
                    ("service", "gFoo"),
                ],
            },
            TestCase {
                name: "repeated_header_values_are_joined",
                path: "/gBar/method1",
                metadata: &[("n1", "v1"), ("n1", "v2"), ("n1", "v3")],
                want: &[("k1", "v1,v2,v3")],
            },
            TestCase {
                name: "empty_header_value_is_present",
                path: "/gBar/method1",
                metadata: &[("n1", ""), ("n2", "v2")],
                want: &[("k1", "")],
            },
            TestCase {
                name: "path_without_slash",
                path: "gBar",
                metadata: &[("n1", "v1")],
                want: &[],
            },
            // The wildcard entry also matches a path with no method, whose
            // method key is then empty.
            TestCase {
                name: "empty_method",
                path: "/gFoo/",
                metadata: &[("n1", "v1")],
                want: &[
                    ("const-key-1", "const-val-1"),
                    ("const-key-2", "const-val-2"),
                    ("host", "dummy-host"),
                    ("k1", "v1"),
                    ("k2", "v1"),
                    ("method", ""),
                    ("service", "gFoo"),
                ],
            },
        ];

        let map = test_key_builder_map();
        for case in cases {
            let metadata = metadata_from(case.metadata);
            let key_map = map.build_key_map(case.path, &metadata, "dummy-host");
            let got: Vec<(&str, &str)> = key_map.iter().collect();
            assert_eq!(got, case.want, "case {}", case.name);
        }
    }

    #[test]
    fn build_key_map_prefers_exact_path_over_wildcard() {
        let map = parse(json!([
            {
                "names": [{ "service": "s" }],
                "constantKeys": { "matched": "wildcard" },
            },
            {
                "names": [{ "service": "s", "method": "m" }],
                "constantKeys": { "matched": "exact" },
            },
        ]))
        .unwrap();
        let metadata = MetadataMap::new();

        let key_map = map.build_key_map("/s/m", &metadata, "host");
        assert_eq!(key_map.iter().collect::<Vec<_>>(), [("matched", "exact")]);

        // Other methods of the service fall back to the wildcard entry.
        let key_map = map.build_key_map("/s/other", &metadata, "host");
        assert_eq!(
            key_map.iter().collect::<Vec<_>>(),
            [("matched", "wildcard")]
        );
    }

    #[test]
    fn build_key_map_matches_mixed_case_header_names() {
        let map = parse(json!([{
            "names": [{ "service": "s" }],
            "headers": [{ "key": "user", "names": ["X-User-ID"] }],
        }]))
        .unwrap();
        let metadata = metadata_from(&[("x-user-id", "alice")]);
        let key_map = map.build_key_map("/s/m", &metadata, "host");
        assert_eq!(key_map.iter().collect::<Vec<_>>(), [("user", "alice")]);
    }

    #[test]
    fn build_key_map_borrows_values() {
        let map = test_key_builder_map();
        let path = "/gFoo/method1";
        let host = "dummy-host";
        let metadata = metadata_from(&[("n1", "v1")]);

        let key_map = map.build_key_map(path, &metadata, host);
        let values: HashMap<&str, &str> = key_map.iter().collect();
        // Each value is the caller's own string, not a copy of it.
        assert!(std::ptr::eq(values["host"], host));
        assert!(std::ptr::eq(values["service"], &path[1..5]));
        assert!(std::ptr::eq(values["method"], &path[6..]));
        // k1 and k2 both read the n1 header.
        let header = metadata.get("n1").unwrap().to_str();
        assert!(std::ptr::eq(values["k1"], header));
        assert!(std::ptr::eq(values["k2"], header));
    }

    #[test]
    fn build_key_map_ignores_metadata_order() {
        let map = test_key_builder_map();
        let first = metadata_from(&[("n2", "v2"), ("n1", "v1")]);
        let second = metadata_from(&[("n1", "v1"), ("n2", "v2")]);
        let key_map = map.build_key_map("/gFoo/method1", &first, "dummy-host");
        let same = map.build_key_map("/gFoo/method1", &second, "dummy-host");
        assert_eq!(key_map, same);
    }

    #[test]
    fn cache_key_hashes_and_compares_like_key_map() {
        let map = test_key_builder_map();
        // The repeated n1 header gives owned (joined) values too.
        let metadata = metadata_from(&[("n1", "v1"), ("n1", "v2")]);
        let key_map = map.build_key_map("/gFoo/method1", &metadata, "dummy-host");
        let cache_key = key_map.to_cache_key();

        let hasher = RandomState::new();
        let borrowed: &dyn CacheKeyRef = &key_map;
        let owned: &dyn CacheKeyRef = cache_key.borrow();
        assert!(borrowed == owned);
        assert_eq!(hasher.hash_one(borrowed), hasher.hash_one(owned));
        assert_eq!(hasher.hash_one(borrowed), hasher.hash_one(&cache_key));
        assert_eq!(cache_key, key_map.to_cache_key());
    }

    #[test]
    fn cache_key_differs_from_other_keys() {
        struct TestCase {
            name: &'static str,
            pairs: &'static [(&'static str, &'static str)],
        }

        let cache_key = cache_key_from(&[("a", "bc"), ("d", "e")]);
        let cases = [
            TestCase {
                name: "different_value",
                pairs: &[("a", "bc"), ("d", "x")],
            },
            TestCase {
                name: "different_key",
                pairs: &[("a", "bc"), ("x", "e")],
            },
            TestCase {
                name: "key_value_boundary",
                pairs: &[("ab", "c"), ("d", "e")],
            },
            TestCase {
                name: "missing_key_value",
                pairs: &[("a", "bc")],
            },
            TestCase {
                name: "extra_key_value",
                pairs: &[("a", "bc"), ("d", "e"), ("f", "g")],
            },
            TestCase {
                name: "empty",
                pairs: &[],
            },
        ];

        let metadata = MetadataMap::new();
        for case in cases {
            let map = constant_key_builder_map(case.pairs);
            let key_map = map.build_key_map("/s/m", &metadata, "dummy-host");
            let owned: &dyn CacheKeyRef = cache_key.borrow();
            assert!(owned != &key_map as &dyn CacheKeyRef, "case {}", case.name);
            assert_ne!(cache_key, key_map.to_cache_key(), "case {}", case.name);
        }
    }

    #[test]
    fn cache_key_heap_size_counts_pairs_and_contents() {
        let pair_size = size_of::<(Box<str>, Box<str>)>();
        assert_eq!(cache_key_from(&[]).heap_size(), 0);
        // The keys and values are 5 bytes in total.
        assert_eq!(
            cache_key_from(&[("a", "bc"), ("d", "e")]).heap_size(),
            2 * pair_size + 5
        );
    }

    #[test]
    fn key_map_finds_cache_keys_in_maps() {
        struct TestCase {
            name: &'static str,
            pairs: &'static [(&'static str, &'static str)],
            want: Option<u32>,
        }

        let cases = [
            TestCase {
                name: "hit",
                pairs: &[("k1", "v1"), ("k2", "v2")],
                want: Some(1),
            },
            TestCase {
                name: "empty_key_hit",
                pairs: &[],
                want: Some(2),
            },
            TestCase {
                name: "miss",
                pairs: &[("k1", "v1")],
                want: None,
            },
        ];

        let first = cache_key_from(&[("k1", "v1"), ("k2", "v2")]);
        let empty = cache_key_from(&[]);
        let mut hash_map = HashMap::new();
        hash_map.insert(first.clone(), 1);
        hash_map.insert(empty.clone(), 2);
        let mut lru_cache = lru::LruCache::unbounded();
        lru_cache.put(first, 1);
        lru_cache.put(empty, 2);

        let metadata = MetadataMap::new();
        for case in cases {
            let map = constant_key_builder_map(case.pairs);
            let key_map = map.build_key_map("/s/m", &metadata, "dummy-host");
            let key: &dyn CacheKeyRef = &key_map;
            assert_eq!(hash_map.get(key).copied(), case.want, "case {}", case.name);
            assert_eq!(lru_cache.get(key).copied(), case.want, "case {}", case.name);
        }
    }
}
