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

//! The RLS data cache.
//!
//! [`DataCache`] maps RLS request keys to the last RLS response for them (the
//! targets and header data, with expiry and stale times) or to the last
//! failure and its backoff. It is bounded by approximate bytes, with LRU
//! eviction that skips recently added entries.

use std::fmt;
use std::time::Duration;
use std::time::Instant;

use grpc::__internal::client::name_resolution::backoff::BackoffConfig;
use grpc::__internal::client::name_resolution::backoff::DEFAULT_EXPONENTIAL_CONFIG;
use grpc::__internal::client::name_resolution::backoff::ExponentialBackoff;
use grpc::StatusError;
use lru::LruCache;

use crate::keys::CacheKey;
use crate::keys::CacheKeyRef;

/// Backoff for retrying a failed RLS request for one data cache entry. These
/// are gRPC's default connection backoff values.
const CACHE_ENTRY_BACKOFF: BackoffConfig = DEFAULT_EXPONENTIAL_CONFIG;

/// LRU eviction skips an entry until this long after it was added, so queued
/// picks can use its response before a too-small cache evicts it.
const MIN_EVICTION_DURATION: Duration = Duration::from_secs(5);

/// The RLS data cache: an LRU of RLS responses keyed by request keys, bounded
/// by approximate bytes.
///
/// `T` is the per-target handle (a child policy reference in the LB policy).
/// Methods that remove entries return them in [`Evicted`] so the caller can
/// drop them after releasing its lock.
///
/// Backoff timers that are replaced or reset, rather than removed with their
/// entry, are the exception: they are cancelled inside the call, while the
/// caller still holds its lock. See [`BackoffTimer`].
pub(crate) struct DataCache<T> {
    /// Unbounded by count; [`DataCache`] enforces the byte limit.
    lru: LruCache<CacheKey, CacheEntry<T>>,
    /// The sum of [`CacheEntry::size`] over all entries.
    size: usize,
    size_limit: usize,
    /// Starts the backoff timer of a failed request; see [`DataCache::new`].
    start_timer: Box<dyn Fn(Duration) -> BackoffTimer + Send + Sync>,
}

/// The cached state for one set of RLS request keys.
#[derive(Debug)]
pub(crate) struct CacheEntry<T> {
    /// The last successful response. `None` until a request succeeds.
    data: Option<Data<T>>,
    /// LRU eviction skips this entry until this time. Set when the entry is
    /// added, and not changed by later updates.
    min_eviction_time: Instant,
    /// The last request's failure, until a request succeeds or backoff is
    /// reset.
    failure: Option<Failure>,
    /// Bytes counted against the cache size limit; see [`entry_size`].
    size: usize,
}

/// The data from a successful RLS response.
#[derive(Debug)]
pub(crate) struct Data<T> {
    /// The targets, in priority order.
    targets: Box<[T]>,
    /// Sent with picks in `x-google-rls-data`.
    header_data: Box<str>,
    /// Picks may use the data until this time.
    expiration: Instant,
    /// After this time a pick refreshes the data.
    stale_time: Instant,
}

#[derive(Debug)]
struct Failure {
    /// Reported to picks that fail while in backoff.
    status: StatusError,
    /// No new RLS request is made for this entry before this time.
    backoff_until: Instant,
    /// The entry isn't removed as expired before this time.
    backoff_expiration: Instant,
    /// Fires at `backoff_until` to re-run queued picks. Dropping it cancels it.
    _timer: BackoffTimer,
    /// Exponential backoff carried across consecutive failures. Taken by a new
    /// RLS request for this entry, and returned with its failure.
    backoff_state: Option<ExponentialBackoff>,
}

/// Cancels a scheduled backoff timer when dropped. Returned by the function
/// passed to [`DataCache::new`].
///
/// The cancel closure can run while the LB policy's lock is held, so it must
/// not block or take that lock. [`DataCache::update_success`],
/// [`DataCache::update_failure`], and [`DataCache::reset_all_backoff`] drop
/// the timer they replace or clear before they return. The timers of removed
/// entries are dropped by the caller, with [`Evicted`].
pub(crate) struct BackoffTimer {
    cancel: Option<Box<dyn FnOnce() + Send + Sync>>,
}

/// Entries removed from the cache, to be dropped after releasing the LB
/// policy's lock.
#[must_use]
#[derive(Debug)]
pub(crate) struct Evicted<T> {
    /// Entries removed from the cache.
    pub(crate) entries: Vec<CacheEntry<T>>,
    /// Targets replaced by a successful response.
    pub(crate) replaced_targets: Box<[T]>,
    /// A removed entry was still in backoff, so its timer won't fire and
    /// queued picks need a new picker.
    pub(crate) backoff_cancelled: bool,
}

impl<T> DataCache<T> {
    /// Creates an empty cache limited to `size_limit` bytes.
    ///
    /// [`DataCache::update_failure`] calls `start_timer` with the backoff
    /// delay of the failed request. It returns the timer that re-runs queued
    /// picks once the delay has passed. It is called before `update_failure`
    /// returns, so while the caller holds its lock. Like the cancel closure of
    /// a [`BackoffTimer`], it must not block or take that lock.
    pub(crate) fn new(
        size_limit: usize,
        start_timer: impl Fn(Duration) -> BackoffTimer + Send + Sync + 'static,
    ) -> Self {
        Self {
            lru: LruCache::unbounded(),
            size: 0,
            size_limit,
            start_timer: Box::new(start_timer),
        }
    }

    /// Looks up `key` and marks it most recently used.
    pub(crate) fn get(&mut self, key: &dyn CacheKeyRef) -> Option<&CacheEntry<T>> {
        self.lru.get(key)
    }

    /// Looks up `key` without changing the LRU order.
    pub(crate) fn peek(&self, key: &dyn CacheKeyRef) -> Option<&CacheEntry<T>> {
        self.lru.peek(key)
    }

    /// Moves the backoff state out of the entry for `key`, for a new RLS
    /// request. Pass it back to [`DataCache::update_failure`] if that request
    /// fails.
    pub(crate) fn take_backoff_state(
        &mut self,
        key: &dyn CacheKeyRef,
    ) -> Option<ExponentialBackoff> {
        self.lru
            .peek_mut(key)?
            .failure
            .as_mut()?
            .backoff_state
            .take()
    }

    /// Records a successful response for `key`, inserting the entry if absent.
    ///
    /// Sets the data, expiring at `now + max_age` and stale at
    /// `now + stale_age`, and clears any failure and backoff, which cancels
    /// the backoff timer. Then evicts entries down to the size limit. The
    /// previous targets are returned in [`Evicted::replaced_targets`].
    pub(crate) fn update_success(
        &mut self,
        key: CacheKey,
        now: Instant,
        targets: Box<[T]>,
        header_data: Box<str>,
        max_age: Duration,
        stale_age: Duration,
    ) -> Evicted<T> {
        self.upsert(key, now, |entry, evicted| {
            entry.failure = None;
            let replaced = entry.data.replace(Data {
                targets,
                header_data,
                expiration: now + max_age,
                stale_time: now + stale_age,
            });
            if let Some(replaced) = replaced {
                evicted.replaced_targets = replaced.targets;
            }
        })
    }

    /// Records a failed RLS request for `key`, inserting the entry if absent.
    ///
    /// Advances `backoff_state` (the state taken by
    /// [`DataCache::take_backoff_state`]), or a new one if it is `None`. For
    /// the resulting `delay`, the entry is in backoff until `now + delay` and
    /// can't be removed as expired before `now + 2 * delay`. Starts a timer
    /// for `delay` with the function passed to [`DataCache::new`], cancelling
    /// any previous one. Then evicts entries down to the size limit.
    pub(crate) fn update_failure(
        &mut self,
        key: CacheKey,
        now: Instant,
        status: StatusError,
        backoff_state: Option<ExponentialBackoff>,
    ) -> Evicted<T> {
        let mut backoff_state = backoff_state.unwrap_or_else(|| {
            ExponentialBackoff::new(CACHE_ENTRY_BACKOFF).expect("CACHE_ENTRY_BACKOFF is valid")
        });
        let delay = backoff_state.backoff_duration();
        let failure = Failure {
            status,
            backoff_until: now + delay,
            backoff_expiration: now + delay * 2,
            _timer: (self.start_timer)(delay),
            backoff_state: Some(backoff_state),
        };
        // Replacing the previous failure cancels its timer.
        self.upsert(key, now, |entry, _| entry.failure = Some(failure))
    }

    /// Sets the size limit to `size_limit` bytes and evicts entries down to it.
    pub(crate) fn resize(&mut self, size_limit: usize, now: Instant) -> Evicted<T> {
        self.size_limit = size_limit;
        let mut evicted = Evicted::default();
        self.shrink_to(size_limit, now, &mut evicted);
        evicted
    }

    /// Removes entries whose data and backoff have both expired and that LRU
    /// eviction could remove.
    pub(crate) fn remove_expired(&mut self, now: Instant) -> Evicted<T> {
        // `LruCache` has no `retain`, so collect the keys first. Only expired
        // keys are cloned.
        let expired: Vec<CacheKey> = self
            .lru
            .iter()
            .filter(|(_, entry)| entry.is_expired(now))
            .map(|(key, _)| key.clone())
            .collect();
        let mut evicted = Evicted::default();
        for key in expired {
            if let Some(entry) = self.lru.pop(&key) {
                self.remove_size(entry, now, &mut evicted);
            }
        }
        evicted
    }

    /// Clears the failure and backoff state of every entry, cancelling their
    /// backoff timers, for when the RLS server becomes reachable again.
    ///
    /// Returns true if an entry was still in backoff, so queued picks need a
    /// new picker.
    pub(crate) fn reset_all_backoff(&mut self, now: Instant) -> bool {
        let mut backoff_cancelled = false;
        for (_, entry) in self.lru.iter_mut() {
            backoff_cancelled |= entry.backoff_status(now).is_some();
            entry.failure = None;
        }
        backoff_cancelled
    }

    /// Returns the number of entries.
    pub(crate) fn len(&self) -> usize {
        self.lru.len()
    }

    /// Returns the approximate size of the entries in bytes.
    pub(crate) fn size(&self) -> usize {
        self.size
    }

    /// Applies `update` to the entry for `key`, inserting an empty entry first
    /// if absent, and marks the entry most recently used. Then recomputes the
    /// entry's size and evicts other entries down to the size limit. The
    /// updated entry is always kept, even if it alone exceeds the limit. Only
    /// a new entry gets an eviction guard; an update doesn't extend it.
    ///
    /// `update` also gets the [`Evicted`] that is returned, to add what it
    /// replaced.
    fn upsert(
        &mut self,
        key: CacheKey,
        now: Instant,
        update: impl FnOnce(&mut CacheEntry<T>, &mut Evicted<T>),
    ) -> Evicted<T> {
        let mut evicted = Evicted::default();
        // The entry stays out of the LRU until room has been made for it, so
        // it can't be evicted itself.
        let mut entry = match self.lru.pop(&key) {
            Some(entry) => {
                self.size -= entry.size;
                entry
            }
            None => CacheEntry::new(now + MIN_EVICTION_DURATION),
        };
        update(&mut entry, &mut evicted);
        // An entry without data has no header data to count.
        let header_data = entry.data.as_ref().map_or("", Data::header_data);
        entry.size = entry_size::<T>(&key, header_data);
        self.shrink_to(
            self.size_limit.saturating_sub(entry.size),
            now,
            &mut evicted,
        );
        self.size += entry.size;
        self.lru.put(key, entry);
        evicted
    }

    /// Evicts least recently used entries until the size is at most `target`,
    /// stopping early at an entry whose eviction guard hasn't passed.
    fn shrink_to(&mut self, target: usize, now: Instant, evicted: &mut Evicted<T>) {
        while self.size > target {
            match self.lru.peek_lru() {
                Some((_, entry)) if entry.min_eviction_time <= now => {}
                _ => break,
            }
            let Some((_, entry)) = self.lru.pop_lru() else {
                break;
            };
            self.remove_size(entry, now, evicted);
        }
    }

    /// Accounts for `entry` having been removed, and adds it to `evicted`.
    fn remove_size(&mut self, entry: CacheEntry<T>, now: Instant, evicted: &mut Evicted<T>) {
        self.size -= entry.size;
        evicted.backoff_cancelled |= entry.backoff_status(now).is_some();
        evicted.entries.push(entry);
    }
}

// Written by hand because the timer function isn't `Debug`.
impl<T: fmt::Debug> fmt::Debug for DataCache<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DataCache")
            .field("lru", &self.lru)
            .field("size", &self.size)
            .field("size_limit", &self.size_limit)
            .finish_non_exhaustive()
    }
}

/// Returns the bytes counted against the cache size limit for an entry with
/// `key` and `header_data`: the key and entry structs, the key's heap
/// allocations, and the header data. Recomputed on each response. Targets
/// aren't counted.
fn entry_size<T>(key: &CacheKey, header_data: &str) -> usize {
    size_of::<(CacheKey, CacheEntry<T>)>() + key.heap_size() + header_data.len()
}

impl<T> CacheEntry<T> {
    fn new(min_eviction_time: Instant) -> Self {
        Self {
            data: None,
            min_eviction_time,
            failure: None,
            size: 0,
        }
    }

    /// Returns the data from the last successful response, if picks may use
    /// it at `now`. `None` if no request has succeeded yet or the data has
    /// expired.
    pub(crate) fn valid_data(&self, now: Instant) -> Option<&Data<T>> {
        self.data.as_ref().filter(|data| data.expiration > now)
    }

    /// Returns true if a pick at `now` should start an RLS request for this
    /// entry, unless one is already pending. That is when the data is stale,
    /// or no request has succeeded yet, and the entry isn't in backoff.
    pub(crate) fn should_refresh(&self, now: Instant) -> bool {
        self.data.as_ref().is_none_or(|data| data.stale_time <= now)
            && self.backoff_status(now).is_none()
    }

    /// Returns the last failure's status if the entry is in backoff at `now`.
    pub(crate) fn backoff_status(&self, now: Instant) -> Option<&StatusError> {
        self.failure
            .as_ref()
            .filter(|failure| failure.backoff_until > now)
            .map(|failure| &failure.status)
    }

    /// Returns true if the data and backoff have both expired at `now`, and
    /// the eviction guard has passed.
    fn is_expired(&self, now: Instant) -> bool {
        self.data.as_ref().is_none_or(|data| data.expiration <= now)
            && self
                .failure
                .as_ref()
                .is_none_or(|failure| failure.backoff_expiration <= now)
            && self.min_eviction_time <= now
    }
}

impl<T> Data<T> {
    /// Returns the targets, in priority order.
    pub(crate) fn targets(&self) -> &[T] {
        &self.targets
    }

    /// Returns the header data to send with picks in `x-google-rls-data`.
    pub(crate) fn header_data(&self) -> &str {
        &self.header_data
    }
}

impl BackoffTimer {
    /// Returns a guard that calls `cancel` when dropped. The LB policy passes a
    /// closure that aborts the timer task. `cancel` can run under the LB
    /// policy's lock; see [`BackoffTimer`].
    pub(crate) fn new(cancel: impl FnOnce() + Send + Sync + 'static) -> Self {
        Self {
            cancel: Some(Box::new(cancel)),
        }
    }
}

impl Drop for BackoffTimer {
    fn drop(&mut self) {
        if let Some(cancel) = self.cancel.take() {
            cancel();
        }
    }
}

impl fmt::Debug for BackoffTimer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BackoffTimer").finish_non_exhaustive()
    }
}

impl<T> Default for Evicted<T> {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            replaced_targets: Box::default(),
            backoff_cancelled: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::ops::Deref;
    use std::ops::DerefMut;
    use std::sync::Arc;
    use std::sync::Mutex;
    use std::sync::atomic::AtomicBool;
    use std::sync::atomic::Ordering;

    use grpc::StatusCodeError;
    use grpc::metadata::MetadataMap;
    use serde_json::json;

    use super::*;
    use crate::keys::KeyBuilderMap;

    const MAX_AGE: Duration = Duration::from_secs(300);
    const STALE_AGE: Duration = Duration::from_secs(200);
    /// The first delay of [`fixed_backoff`].
    const BACKOFF_DELAY: Duration = Duration::from_secs(60);

    /// A [`DataCache`] whose backoff timers are fakes that tests can inspect.
    struct TestCache {
        cache: DataCache<String>,
        /// The timers the cache has started, oldest first.
        timers: Arc<Mutex<Vec<FakeTimer>>>,
    }

    /// A backoff timer started by a [`TestCache`].
    #[derive(Clone)]
    struct FakeTimer {
        /// The delay the timer was started with.
        delay: Duration,
        /// Set when the timer is cancelled.
        cancelled: Arc<AtomicBool>,
    }

    impl TestCache {
        fn new(size_limit: usize) -> Self {
            let timers: Arc<Mutex<Vec<FakeTimer>>> = Arc::default();
            let started = timers.clone();
            let cache = DataCache::new(size_limit, move |delay| {
                let timer = FakeTimer {
                    delay,
                    cancelled: Arc::default(),
                };
                started.lock().unwrap().push(timer.clone());
                BackoffTimer::new(move || timer.cancelled.store(true, Ordering::SeqCst))
            });
            Self { cache, timers }
        }
    }

    impl Deref for TestCache {
        type Target = DataCache<String>;

        fn deref(&self) -> &Self::Target {
            &self.cache
        }
    }

    impl DerefMut for TestCache {
        fn deref_mut(&mut self) -> &mut Self::Target {
            &mut self.cache
        }
    }

    /// Returns the cache key for an RPC whose only key, `name`, has the value
    /// `name`.
    fn key(name: &str) -> CacheKey {
        // The key's value is the host of the RPC.
        let key_builders: KeyBuilderMap = serde_json::from_value(json!([{
            "names": [{ "service": "s" }],
            "extraKeys": { "host": "name" },
        }]))
        .unwrap();
        let metadata = MetadataMap::new();
        key_builders
            .build_key_map("/s/m", &metadata, name)
            .to_cache_key()
    }

    /// The size of the entry for `key(name)` with `header_data`.
    fn size_of_entry(name: &str, header_data: &str) -> usize {
        entry_size::<String>(&key(name), header_data)
    }

    fn contains(cache: &DataCache<String>, name: &str) -> bool {
        cache.peek(&key(name)).is_some()
    }

    /// Returns the entry for `key(name)`, without changing the LRU order.
    fn peek<'a>(cache: &'a DataCache<String>, name: &str) -> &'a CacheEntry<String> {
        cache.peek(&key(name)).unwrap()
    }

    /// Records a success for `name` whose only target is `name`.
    fn succeed(
        cache: &mut DataCache<String>,
        name: &str,
        header_data: &str,
        now: Instant,
    ) -> Evicted<String> {
        succeed_for(cache, name, header_data, now, MAX_AGE)
    }

    /// Like [`succeed`], with data that expires after `max_age`.
    fn succeed_for(
        cache: &mut DataCache<String>,
        name: &str,
        header_data: &str,
        now: Instant,
        max_age: Duration,
    ) -> Evicted<String> {
        let evicted = cache.update_success(
            key(name),
            now,
            [name.to_string()].into(),
            header_data.into(),
            max_age,
            STALE_AGE.min(max_age),
        );
        assert_size_is_sum_of_entries(cache);
        evicted
    }

    /// Backoff without jitter: `base_delay`, then doubling.
    fn backoff(base_delay: Duration) -> ExponentialBackoff {
        ExponentialBackoff::new(BackoffConfig {
            base_delay,
            multiplier: 2.0,
            jitter: 0.0,
            max_delay: Duration::from_secs(1000),
        })
        .unwrap()
    }

    /// Backoff without jitter: [`BACKOFF_DELAY`], then doubling.
    fn fixed_backoff() -> ExponentialBackoff {
        backoff(BACKOFF_DELAY)
    }

    /// The result of [`fail`].
    struct FailResult {
        evicted: Evicted<String>,
        /// The delay passed to the timer.
        delay: Duration,
        /// Set when the timer is cancelled.
        cancelled: Arc<AtomicBool>,
    }

    impl FailResult {
        fn timer_cancelled(&self) -> bool {
            self.cancelled.load(Ordering::SeqCst)
        }
    }

    /// Records a failure for `name`, and checks that it starts one timer.
    fn fail(
        cache: &mut TestCache,
        name: &str,
        backoff_state: Option<ExponentialBackoff>,
        now: Instant,
    ) -> FailResult {
        let timers_before = cache.timers.lock().unwrap().len();
        let evicted = cache.update_failure(
            key(name),
            now,
            StatusError::new(StatusCodeError::Unavailable, format!("{name} failed")),
            backoff_state,
        );
        assert_size_is_sum_of_entries(cache);
        let timers = cache.timers.lock().unwrap();
        assert_eq!(timers.len(), timers_before + 1);
        let timer = timers[timers_before].clone();
        FailResult {
            evicted,
            delay: timer.delay,
            cancelled: timer.cancelled,
        }
    }

    fn assert_cache_backoff_delay(delay: Duration) {
        let base = CACHE_ENTRY_BACKOFF.base_delay.as_secs_f64();
        let jitter = CACHE_ENTRY_BACKOFF.jitter;
        let range = base * (1.0 - jitter)..=base * (1.0 + jitter);
        assert!(range.contains(&delay.as_secs_f64()), "{delay:?}");
    }

    fn assert_size_is_sum_of_entries(cache: &DataCache<String>) {
        let sum: usize = cache.lru.iter().map(|(_, entry)| entry.size).sum();
        assert_eq!(cache.size(), sum);
    }

    /// Returns the first target of each evicted entry, whether or not its data
    /// has expired.
    fn evicted_targets(evicted: &Evicted<String>) -> Vec<&str> {
        evicted
            .entries
            .iter()
            .map(|entry| entry.data.as_ref().unwrap().targets[0].as_str())
            .collect()
    }

    #[test]
    fn update_success_inserts_entry() {
        let now = Instant::now();
        let mut cache = TestCache::new(usize::MAX);
        let evicted = succeed(&mut cache, "a", "header", now);
        assert!(evicted.entries.is_empty());
        assert!(evicted.replaced_targets.is_empty());

        let entry = peek(&cache, "a");
        let data = entry.valid_data(now).unwrap();
        assert_eq!(data.targets(), ["a"]);
        assert_eq!(data.header_data(), "header");
        assert!(
            entry
                .valid_data(now + MAX_AGE - Duration::from_secs(1))
                .is_some()
        );
        assert!(entry.valid_data(now + MAX_AGE).is_none());
        assert!(!entry.should_refresh(now + STALE_AGE - Duration::from_secs(1)));
        assert!(entry.should_refresh(now + STALE_AGE));
        assert!(entry.backoff_status(now).is_none());
        assert_eq!(cache.len(), 1);
        assert_eq!(cache.size(), size_of_entry("a", "header"));
    }

    #[test]
    fn update_success_returns_replaced_targets() {
        let now = Instant::now();
        let mut cache = TestCache::new(usize::MAX);
        let _ = succeed(&mut cache, "a", "", now);
        let evicted = cache.update_success(
            key("a"),
            now,
            ["b".to_string()].into(),
            "".into(),
            MAX_AGE,
            STALE_AGE,
        );
        assert_eq!(&*evicted.replaced_targets, ["a"]);
        assert!(evicted.entries.is_empty());
        let data = peek(&cache, "a").valid_data(now).unwrap();
        assert_eq!(data.targets(), ["b"]);
        assert_eq!(cache.len(), 1);
    }

    #[test]
    fn lookup_with_borrowed_key_map() {
        let now = Instant::now();
        let mut cache = TestCache::new(usize::MAX);
        // RPCs to service `full` have the keys k1 (the host) and k2 (the
        // method). RPCs to service `partial` have only k1.
        let key_builders: KeyBuilderMap = serde_json::from_value(json!([
            {
                "names": [{ "service": "full" }],
                "extraKeys": { "host": "k1", "method": "k2" },
            },
            {
                "names": [{ "service": "partial" }],
                "extraKeys": { "host": "k1" },
            },
        ]))
        .unwrap();
        let metadata = MetadataMap::new();
        let key_map = key_builders.build_key_map("/full/v2", &metadata, "v1");
        let _ = cache.update_success(
            key_map.to_cache_key(),
            now,
            ["target".to_string()].into(),
            "".into(),
            MAX_AGE,
            STALE_AGE,
        );
        let entry = cache.get(&key_map).unwrap();
        assert_eq!(entry.valid_data(now).unwrap().targets(), ["target"]);
        let entry = cache.peek(&key_map).unwrap();
        assert_eq!(entry.valid_data(now).unwrap().targets(), ["target"]);
        let partial = key_builders.build_key_map("/partial/v2", &metadata, "v1");
        assert!(cache.peek(&partial).is_none());
    }

    #[test]
    fn eviction_follows_lru_order() {
        enum Lookup {
            None,
            Get,
            Peek,
        }
        struct TestCase {
            name: &'static str,
            lookup_a: Lookup,
            want_evicted: &'static str,
        }

        let cases = [
            TestCase {
                name: "no_lookup",
                lookup_a: Lookup::None,
                want_evicted: "a",
            },
            TestCase {
                name: "get_marks_most_recently_used",
                lookup_a: Lookup::Get,
                want_evicted: "b",
            },
            TestCase {
                name: "peek_keeps_order",
                lookup_a: Lookup::Peek,
                want_evicted: "a",
            },
        ];

        let now = Instant::now();
        for case in cases {
            let mut cache = TestCache::new(2 * size_of_entry("a", ""));
            let _ = succeed(&mut cache, "a", "", now);
            let _ = succeed(&mut cache, "b", "", now);
            match case.lookup_a {
                Lookup::None => {}
                Lookup::Get => assert!(cache.get(&key("a")).is_some()),
                Lookup::Peek => assert!(cache.peek(&key("a")).is_some()),
            }

            let evicted = succeed(&mut cache, "c", "", now + MIN_EVICTION_DURATION);
            assert_eq!(
                evicted_targets(&evicted),
                [case.want_evicted],
                "case {}",
                case.name
            );
            assert_eq!(cache.len(), 2, "case {}", case.name);
        }
    }

    #[test]
    fn size_tracks_header_data() {
        let now = Instant::now();
        let mut cache = TestCache::new(usize::MAX);
        let _ = succeed(&mut cache, "a", "", now);
        let _ = succeed(&mut cache, "b", "", now);
        assert_eq!(cache.size(), 2 * size_of_entry("a", ""));

        let _ = succeed(&mut cache, "a", "longer header", now);
        assert_eq!(
            cache.size(),
            size_of_entry("a", "longer header") + size_of_entry("b", "")
        );

        let _ = succeed(&mut cache, "a", "", now);
        assert_eq!(cache.size(), 2 * size_of_entry("a", ""));

        // A failure keeps the data, so the size doesn't change.
        let _ = fail(&mut cache, "a", None, now);
        assert_eq!(cache.size(), 2 * size_of_entry("a", ""));
    }

    #[test]
    fn growing_header_data_evicts_older_entries() {
        let start = Instant::now();
        let mut cache = TestCache::new(2 * size_of_entry("a", ""));
        let _ = succeed(&mut cache, "a", "", start);
        let _ = succeed(&mut cache, "b", "", start);
        let now = start + MIN_EVICTION_DURATION;

        // "b" grows, so the cache no longer fits both entries.
        let evicted = succeed(&mut cache, "b", "longer header", now);
        assert_eq!(evicted_targets(&evicted), ["a"]);
        assert_eq!(&*evicted.replaced_targets, ["b"]);
        assert_eq!(cache.size(), size_of_entry("b", "longer header"));

        // "b" is kept even when it alone exceeds the limit.
        let oversized = "x".repeat(cache.size_limit);
        let evicted = succeed(&mut cache, "b", &oversized, now + MIN_EVICTION_DURATION);
        assert!(evicted.entries.is_empty());
        assert!(contains(&cache, "b"));
        assert_eq!(cache.size(), size_of_entry("b", &oversized));
        assert!(cache.size() > cache.size_limit);
    }

    #[test]
    fn eviction_stops_at_guarded_entries() {
        let start = Instant::now();
        let mut cache = TestCache::new(size_of_entry("a", ""));
        let _ = succeed(&mut cache, "a", "", start);

        // "a" is still guarded, so the cache goes over its limit.
        let evicted = succeed(&mut cache, "b", "", start + Duration::from_secs(1));
        assert!(evicted.entries.is_empty());
        assert_eq!(cache.len(), 2);
        assert!(cache.size() > cache.size_limit);

        // Once the guard passes, the next eviction trims the cache.
        let size_limit = cache.size_limit;
        let evicted = cache.resize(size_limit, start + MIN_EVICTION_DURATION);
        assert_eq!(evicted_targets(&evicted), ["a"]);
        assert!(contains(&cache, "b"));
        assert_eq!(cache.size(), size_of_entry("b", ""));
    }

    #[test]
    fn updates_do_not_extend_eviction_guard() {
        let start = Instant::now();
        let update_time = start + MIN_EVICTION_DURATION - Duration::from_secs(1);
        for (case, update_fails) in [("success", false), ("failure", true)] {
            let mut cache = TestCache::new(size_of_entry("a", ""));
            let _ = succeed(&mut cache, "a", "", start);
            if update_fails {
                let _ = fail(&mut cache, "a", None, update_time);
            } else {
                let _ = succeed(&mut cache, "a", "", update_time);
            }

            // "a" can be evicted once the guard from its insertion passes.
            let evicted = succeed(&mut cache, "b", "", start + MIN_EVICTION_DURATION);
            assert_eq!(evicted_targets(&evicted), ["a"], "case {case}");
            assert!(contains(&cache, "b"), "case {case}");
            assert_eq!(cache.len(), 1, "case {case}");
        }
    }

    #[test]
    fn oversized_entry_is_inserted() {
        let now = Instant::now();
        let mut cache = TestCache::new(1);
        let _ = succeed(&mut cache, "a", "", now);
        assert!(contains(&cache, "a"));
        assert_eq!(cache.size(), size_of_entry("a", ""));
    }

    #[test]
    fn resize_evicts_oldest_first() {
        let start = Instant::now();
        let entry_size = size_of_entry("a", "");
        let mut cache = TestCache::new(3 * entry_size);
        for name in ["a", "b", "c"] {
            let _ = succeed(&mut cache, name, "", start);
        }
        let now = start + MIN_EVICTION_DURATION;

        let evicted = cache.resize(4 * entry_size, now);
        assert!(evicted.entries.is_empty());
        assert_eq!(cache.len(), 3);

        let evicted = cache.resize(entry_size, now);
        assert_eq!(evicted_targets(&evicted), ["a", "b"]);
        assert!(contains(&cache, "c"));
        assert_eq!(cache.size(), entry_size);
    }

    #[test]
    fn resize_reports_cancelled_backoff() {
        struct TestCase {
            name: &'static str,
            /// How long after the failure the cache is resized.
            resize_after: Duration,
            want_cancelled: bool,
        }

        let cases = [
            TestCase {
                name: "in_backoff",
                resize_after: MIN_EVICTION_DURATION,
                want_cancelled: true,
            },
            TestCase {
                name: "backoff_ended",
                resize_after: BACKOFF_DELAY,
                want_cancelled: false,
            },
        ];

        let start = Instant::now();
        for case in cases {
            let mut cache = TestCache::new(usize::MAX);
            let _ = fail(&mut cache, "a", Some(fixed_backoff()), start);

            let evicted = cache.resize(0, start + case.resize_after);
            assert_eq!(evicted.entries.len(), 1, "case {}", case.name);
            assert_eq!(
                evicted.backoff_cancelled, case.want_cancelled,
                "case {}",
                case.name
            );
            assert_eq!(cache.len(), 0, "case {}", case.name);
            assert_eq!(cache.size(), 0, "case {}", case.name);
        }
    }

    #[test]
    fn update_failure_backs_off() {
        let start = Instant::now();
        let mut cache = TestCache::new(usize::MAX);
        let result = fail(&mut cache, "a", Some(fixed_backoff()), start);
        assert_eq!(result.delay, BACKOFF_DELAY);
        assert!(!result.timer_cancelled());

        let entry = peek(&cache, "a");
        assert!(entry.valid_data(start).is_none());
        let status = entry.backoff_status(start).unwrap();
        assert_eq!(status.code(), StatusCodeError::Unavailable);
        assert_eq!(status.message(), "a failed");
        assert!(
            entry
                .backoff_status(start + BACKOFF_DELAY - Duration::from_secs(1))
                .is_some()
        );
        assert!(entry.backoff_status(start + BACKOFF_DELAY).is_none());

        // The entry can't be removed until twice the delay has passed.
        let evicted = cache.remove_expired(start + 2 * BACKOFF_DELAY - Duration::from_secs(1));
        assert!(evicted.entries.is_empty());
        let evicted = cache.remove_expired(start + 2 * BACKOFF_DELAY);
        assert_eq!(evicted.entries.len(), 1);
        assert!(!evicted.backoff_cancelled);
        assert_eq!(cache.len(), 0);
        assert_eq!(cache.size(), 0);
    }

    #[test]
    fn backoff_state_grows_across_failures() {
        let now = Instant::now();
        let mut cache = TestCache::new(usize::MAX);
        let _ = fail(&mut cache, "a", Some(fixed_backoff()), now);

        // A new request takes the state and returns it with its failure.
        let backoff_state = cache.take_backoff_state(&key("a"));
        assert!(backoff_state.is_some());
        assert!(cache.take_backoff_state(&key("a")).is_none());
        let result = fail(&mut cache, "a", backoff_state, now);
        assert_eq!(result.delay, 2 * BACKOFF_DELAY);

        // Without a returned state, a new one starts, even though the entry
        // still holds the old one.
        let result = fail(&mut cache, "a", None, now);
        assert_cache_backoff_delay(result.delay);

        // The same goes for a key with no entry.
        let result = fail(&mut cache, "b", None, now);
        assert_cache_backoff_delay(result.delay);
    }

    #[test]
    fn second_failure_cancels_first_timer() {
        let now = Instant::now();
        let mut cache = TestCache::new(usize::MAX);
        let first = fail(&mut cache, "a", None, now);
        let second = fail(&mut cache, "a", None, now);
        assert!(first.timer_cancelled());
        assert!(!second.timer_cancelled());
        assert!(first.evicted.entries.is_empty());
        assert!(second.evicted.entries.is_empty());
    }

    #[test]
    fn update_success_clears_failure() {
        let now = Instant::now();
        let mut cache = TestCache::new(usize::MAX);
        let result = fail(&mut cache, "a", Some(fixed_backoff()), now);
        let _ = succeed(&mut cache, "a", "", now);
        assert!(result.timer_cancelled());

        let entry = peek(&cache, "a");
        assert!(entry.backoff_status(now).is_none());
        assert!(entry.valid_data(now).is_some());
        assert!(cache.take_backoff_state(&key("a")).is_none());
    }

    #[test]
    fn should_refresh_when_stale_and_not_in_backoff() {
        let start = Instant::now();
        let mut cache = TestCache::new(usize::MAX);

        // An entry that never succeeded refreshes once its backoff ends.
        let _ = fail(&mut cache, "failed", Some(fixed_backoff()), start);
        let entry = peek(&cache, "failed");
        assert!(!entry.should_refresh(start));
        assert!(!entry.should_refresh(start + BACKOFF_DELAY - Duration::from_secs(1)));
        assert!(entry.should_refresh(start + BACKOFF_DELAY));

        // Data refreshes once it is stale.
        let _ = succeed(&mut cache, "stale", "", start);
        let stale_time = start + STALE_AGE;
        let entry = peek(&cache, "stale");
        assert!(!entry.should_refresh(stale_time - Duration::from_secs(1)));
        assert!(entry.should_refresh(stale_time));

        // Stale data doesn't refresh while a failed refresh is in backoff.
        let _ = fail(&mut cache, "stale", Some(fixed_backoff()), stale_time);
        let entry = peek(&cache, "stale");
        assert!(!entry.should_refresh(stale_time));
        assert!(entry.should_refresh(stale_time + BACKOFF_DELAY));

        // Resetting backoff lets both entries refresh at once.
        assert!(cache.reset_all_backoff(stale_time));
        for name in ["failed", "stale"] {
            let entry = peek(&cache, name);
            assert!(entry.should_refresh(stale_time), "{name}");
        }
    }

    #[test]
    fn failed_refresh_keeps_data() {
        let now = Instant::now();
        let mut cache = TestCache::new(usize::MAX);
        let _ = succeed(&mut cache, "a", "header", now);
        let _ = fail(&mut cache, "a", Some(fixed_backoff()), now);

        // Picks keep using the data while the entry is in backoff.
        let entry = peek(&cache, "a");
        assert!(entry.backoff_status(now).is_some());
        let data = entry.valid_data(now).unwrap();
        assert_eq!(data.targets(), ["a"]);
        assert_eq!(data.header_data(), "header");
        assert!(
            entry
                .valid_data(now + MAX_AGE - Duration::from_secs(1))
                .is_some()
        );
        assert!(entry.valid_data(now + MAX_AGE).is_none());
    }

    #[test]
    fn remove_expired_removes_only_expired_entries() {
        let start = Instant::now();
        let mut cache = TestCache::new(usize::MAX);
        let short_age = Duration::from_secs(10);
        let _ = succeed(&mut cache, "fresh", "", start);
        let _ = succeed_for(&mut cache, "data_expired", "", start, short_age);
        let _ = fail(&mut cache, "in_backoff", Some(fixed_backoff()), start);
        let short_backoff = backoff(Duration::from_secs(1));
        let _ = fail(&mut cache, "backoff_expired", Some(short_backoff), start);
        let _ = succeed_for(&mut cache, "data_expired_in_backoff", "", start, short_age);
        let _ = fail(
            &mut cache,
            "data_expired_in_backoff",
            Some(fixed_backoff()),
            start,
        );
        let now = start + Duration::from_secs(30);
        let guarded_time = now - Duration::from_secs(1);
        let _ = succeed_for(&mut cache, "guarded", "", guarded_time, Duration::ZERO);

        let evicted = cache.remove_expired(now);
        assert!(!evicted.backoff_cancelled);
        // "data_expired" and "backoff_expired" are removed.
        assert_eq!(evicted.entries.len(), 2);
        for name in ["fresh", "in_backoff", "data_expired_in_backoff", "guarded"] {
            assert!(contains(&cache, name), "{name}");
        }
        assert_eq!(cache.len(), 4);
        assert_size_is_sum_of_entries(&cache);
    }

    #[test]
    fn reset_all_backoff_cancels_timers_and_resets_delay() {
        let now = Instant::now();
        let mut cache = TestCache::new(usize::MAX);
        let _ = succeed(&mut cache, "a", "", now);
        assert!(!cache.reset_all_backoff(now));

        let first = fail(&mut cache, "a", Some(fixed_backoff()), now);
        let second = fail(&mut cache, "b", Some(fixed_backoff()), now);
        assert!(cache.reset_all_backoff(now));
        assert!(first.timer_cancelled());
        assert!(second.timer_cancelled());
        for name in ["a", "b"] {
            assert!(peek(&cache, name).backoff_status(now).is_none());
            assert!(cache.take_backoff_state(&key(name)).is_none());
        }
        // The data survives the reset.
        assert!(peek(&cache, "a").valid_data(now).is_some());

        // The next failure starts from the base delay.
        let result = fail(&mut cache, "a", None, now);
        assert_cache_backoff_delay(result.delay);

        // A backoff that already ended isn't reported as cancelled.
        assert!(!cache.reset_all_backoff(now + Duration::from_secs(10)));
    }

    #[test]
    fn evicted_entries_cancel_timers_when_dropped() {
        let start = Instant::now();
        let mut cache = TestCache::new(size_of_entry("a", ""));
        let failure = fail(&mut cache, "a", Some(fixed_backoff()), start);

        // "a" is unguarded but still in backoff.
        let evicted = succeed(&mut cache, "b", "", start + MIN_EVICTION_DURATION);
        assert_eq!(evicted.entries.len(), 1);
        assert!(evicted.backoff_cancelled);
        assert!(!contains(&cache, "a"));
        assert!(!failure.timer_cancelled());

        drop(evicted);
        assert!(failure.timer_cancelled());
    }
}
