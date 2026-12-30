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

//! Recording of the loads reported to an LRS server.
//!
//! Load balancing policies get recorders from a [`LoadStore`]: a
//! [`ClusterLocalityStats`] for each locality they send calls to, and a
//! [`ClusterLevelStats`] for each cluster they drop calls for.
//!
//! The LRS worker takes the recorded loads from the server's [`LoadReporter`].

use std::borrow::Borrow;
use std::collections::HashMap;
use std::collections::HashSet;
use std::fmt;
use std::mem;
use std::ptr;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::MutexGuard;
use std::sync::PoisonError;
use std::sync::atomic::AtomicU64;
use std::sync::atomic::AtomicUsize;
use std::sync::atomic::Ordering::Acquire;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::atomic::Ordering::Release;
use std::time::Duration;
use std::time::Instant;

use tokio::sync::Notify;
use tokio::sync::futures::Notified;

use crate::lrs::backend_metrics::BackendMetricPropagation;
use crate::lrs::backend_metrics::BackendMetrics;
use crate::lrs::message::ClusterStats;
use crate::lrs::message::DroppedRequests;
use crate::lrs::message::EndpointLoadMetricStats;
use crate::lrs::message::UnnamedEndpointLoadMetricStats;
use crate::lrs::message::UpstreamLocalityStats;
use crate::message::Locality;

/// Locks `mutex`, ignoring poisoning: the data protected by the mutexes in
/// this module is left consistent between operations, even if a thread
/// panicked while holding the lock.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Creates recorders for loads reported to one LRS server. Cheap to clone.
///
/// Reporting to the server continues while any `LoadStore` for it, or any
/// recorder or [`CallTracker`] created from one, exists, so that calls in
/// progress when the last `LoadStore` is dropped can still be reported.
///
/// Reporting is best-effort. When the last of these is dropped, any unreported
/// loads are sent in the background, but they are lost if the server can't be
/// reached, or doesn't respond, within a few seconds, or if the stream breaks
/// while they are being sent.
///
/// Recorders still work if reporting stops abnormally (for example, if the
/// worker task panics), but their loads are never reported.
pub struct LoadStore {
    /// The reporter counts the `LoadStore`s that point to it, including those
    /// held by recorders. When there are none, the LRS worker stops after
    /// reporting the remaining loads. The worker and the client point to the
    /// reporter directly, without a `LoadStore`, so they aren't counted.
    reporter: Arc<LoadReporter>,
}

impl Clone for LoadStore {
    fn clone(&self) -> Self {
        self.reporter.new_store()
    }
}

impl Drop for LoadStore {
    fn drop(&mut self) {
        self.reporter.remove_store();
    }
}

/// Prints only the address of the reporter, which identifies the LRS server's
/// store: printing its contents would lock it, and list the counters of every
/// cluster and locality.
impl fmt::Debug for LoadStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LoadStore")
            .field("reporter", &Arc::as_ptr(&self.reporter))
            .finish()
    }
}

impl LoadStore {
    /// Returns a recorder for cluster-level stats, such as dropped calls.
    ///
    /// Briefly locks a registry shared with the LRS worker.
    pub fn cluster_level_stats(
        &self,
        cluster_name: &str,
        eds_service_name: &str,
    ) -> ClusterLevelStats {
        let counters = lock(&self.reporter.registry)
            .entry(cluster_name, eds_service_name)
            .cluster_level
            .get_or_insert_default()
            .clone();
        ClusterLevelStats {
            counters,
            _store: self.clone(),
        }
    }

    /// Returns a recorder for calls sent to endpoints in `locality`.
    ///
    /// `propagation` selects which backend metrics passed to
    /// [`CallTracker::finish_with_metrics`] are recorded. Recorders for the
    /// same locality share counters even if their configs differ, as while a
    /// cluster update is rolled out.
    ///
    /// Briefly locks a registry shared with the LRS worker.
    pub fn locality_stats(
        &self,
        cluster_name: &str,
        eds_service_name: &str,
        locality: &Locality,
        propagation: Arc<BackendMetricPropagation>,
    ) -> ClusterLocalityStats {
        let counters = {
            let mut registry = lock(&self.reporter.registry);
            let localities = &mut registry.entry(cluster_name, eds_service_name).localities;
            // Look up before inserting, to clone the locality only when
            // creating new counters.
            match localities.get(locality) {
                Some(counters) => counters.clone(),
                None => localities.entry(locality.clone()).or_default().clone(),
            }
        };
        ClusterLocalityStats {
            recorder: Arc::new(LocalityRecorder {
                counters,
                propagation,
                _store: self.clone(),
            }),
        }
    }
}

/// Records stats for one (cluster, EDS service) that aren't specific to a
/// locality. Cheap to clone. Keeps reporting to its server running.
#[derive(Debug, Clone)]
pub struct ClusterLevelStats {
    counters: Arc<ClusterLevelCounters>,
    /// Keeps reporting running, so that drops recorded after the caller drops
    /// its last `LoadStore` are still reported.
    _store: LoadStore,
}

impl ClusterLevelStats {
    /// Records a call dropped because of the EDS drop_overload `category`.
    ///
    /// Takes a short lock, shared by the recorders for the same cluster.
    pub fn record_drop(&self, category: &str) {
        let mut drops = lock(&self.counters.categorized_drops);
        if let Some(count) = drops.get_mut(category) {
            *count += 1;
        } else {
            drops.insert(category.to_owned(), 1);
        }
    }

    /// Records a call dropped for a reason without a category, such as
    /// circuit breaking. Counted only in the total.
    ///
    /// Lock-free.
    pub fn record_uncategorized_drop(&self) {
        self.counters.uncategorized_drops.fetch_add(1, Relaxed);
    }
}

/// Records calls for one (cluster, EDS service, locality). Cheap to clone.
/// It and its call trackers keep reporting to its server running.
#[derive(Debug, Clone)]
pub struct ClusterLocalityStats {
    recorder: Arc<LocalityRecorder>,
}

impl ClusterLocalityStats {
    /// Records a call start, and returns a tracker to record its end.
    ///
    /// Lock-free.
    pub fn start_call(&self) -> CallTracker {
        let counters = &self.recorder.counters;
        counters.issued.fetch_add(1, Relaxed);
        counters.in_progress.fetch_add(1, Relaxed);
        CallTracker {
            recorder: Some(self.recorder.clone()),
        }
    }
}

/// A locality's counters, and the propagation config of the `locality_stats`
/// call that returned them. Shared by a recorder's clones and call trackers.
#[derive(Debug)]
struct LocalityRecorder {
    counters: Arc<LocalityCounters>,
    propagation: Arc<BackendMetricPropagation>,
    /// Keeps reporting running, so that calls finishing after the caller drops
    /// its last `LoadStore` are still reported.
    _store: LoadStore,
}

/// Tracks one call started on a [`ClusterLocalityStats`].
///
/// Keeps the recorder's counters alive until the call ends. If dropped
/// without calling [`finish`](Self::finish) or
/// [`finish_with_metrics`](Self::finish_with_metrics), for example because the
/// call's future was cancelled, the call is recorded as failed, so the
/// in-progress count never leaks.
#[derive(Debug)]
#[must_use = "dropping the tracker immediately records the call as failed"]
pub struct CallTracker {
    /// Set until the end of the call is recorded.
    recorder: Option<Arc<LocalityRecorder>>,
}

impl CallTracker {
    /// Records the end of a call that returned no backend metrics.
    ///
    /// Lock-free.
    pub fn finish(mut self, outcome: CallOutcome) {
        if let Some(recorder) = self.recorder.take() {
            recorder.counters.record_finish(outcome);
        }
    }

    /// Records the end of the call, and the backend metrics it returned, as
    /// allowed by the recorder's [`BackendMetricPropagation`].
    ///
    /// Takes a short lock, shared by the recorders for the same locality,
    /// unless the recorder's config propagates no metrics.
    ///
    /// The named metrics are iterated while holding that lock on the locality's
    /// counters. To avoid deadlocks, iterating them must neither get
    /// recorders from a [`LoadStore`] (load reports take the locality's lock
    /// while holding the one taken to get recorders), nor call
    /// `finish_with_metrics` on any locality (it takes that locality's lock).
    /// Other recording methods are safe to call.
    pub fn finish_with_metrics<N, K, V>(mut self, outcome: CallOutcome, metrics: BackendMetrics<N>)
    where
        N: IntoIterator<Item = (K, V)>,
        K: AsRef<str>,
        V: Borrow<f64>,
    {
        let Some(recorder) = self.recorder.take() else {
            return;
        };
        recorder.counters.record_finish(outcome);
        let propagation = &*recorder.propagation;
        if !propagation.propagates_any() {
            return;
        }
        let backend_metrics = &recorder.counters.backend_metrics;
        let mut sums = lock(backend_metrics);
        if propagation.propagates_cpu_utilization() {
            sums.cpu_utilization.add(metrics.cpu_utilization);
        }
        if propagation.propagates_mem_utilization() {
            sums.mem_utilization.add(metrics.mem_utilization);
        }
        if propagation.propagates_application_utilization() {
            sums.application_utilization
                .add(metrics.application_utilization);
        }
        if !propagation.propagates_named_metrics() {
            return;
        }
        // Iterating the caller's data with the lock held avoids
        // collecting it into a buffer first.
        for (key, value) in metrics.named_metrics {
            let key = key.as_ref();
            if !propagation.propagates_named_metric(key) {
                continue;
            }
            let value = *value.borrow();
            // Look up before inserting, to allocate a key only the
            // first time it is recorded.
            if let Some(sum) = sums.named_metrics.get_mut(key) {
                sum.add(value);
            } else {
                let mut sum = MetricSum::default();
                sum.add(value);
                sums.named_metrics.insert(key.to_owned(), sum);
            }
        }
    }
}

impl Drop for CallTracker {
    fn drop(&mut self) {
        // Records without backend metrics, so that it only uses atomics:
        // dropping a tracker never locks the counters.
        if let Some(recorder) = self.recorder.take() {
            recorder.counters.record_finish(CallOutcome::Failed);
        }
    }
}

/// How a tracked call ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallOutcome {
    /// The call succeeded.
    Succeeded,
    /// The call failed.
    Failed,
}

/// Counters of a [`ClusterLevelStats`].
#[derive(Default)]
struct ClusterLevelCounters {
    uncategorized_drops: AtomicU64,
    /// Locked only by `record_drop` and snapshots.
    categorized_drops: Mutex<HashMap<String, u64>>,
}

/// Prints the address of the categorized drops, which is the same for all the
/// recorders of a cluster, rather than their contents: formatting the mutex
/// would lock it.
impl fmt::Debug for ClusterLevelCounters {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ClusterLevelCounters")
            .field("uncategorized_drops", &self.uncategorized_drops)
            .field("categorized_drops", &ptr::from_ref(&self.categorized_drops))
            .finish()
    }
}

impl ClusterLevelCounters {
    /// Returns the total number of drops and the drops per category since the
    /// previous snapshot, and resets them.
    fn take_drops(&self) -> (u64, Vec<DroppedRequests>) {
        let uncategorized = self.uncategorized_drops.swap(0, Relaxed);
        let categorized = mem::take(&mut *lock(&self.categorized_drops));
        let mut total = uncategorized;
        let dropped_requests = categorized
            .into_iter()
            .map(|(category, dropped_count)| {
                total += dropped_count;
                DroppedRequests {
                    category,
                    dropped_count,
                }
            })
            .collect();
        (total, dropped_requests)
    }
}

/// Counters of a [`ClusterLocalityStats`].
#[derive(Default)]
struct LocalityCounters {
    issued: AtomicU64,
    /// A gauge: not reset by snapshots.
    in_progress: AtomicU64,
    succeeded: AtomicU64,
    failed: AtomicU64,
    /// Locked only by calls finished with metrics to propagate, and snapshots.
    backend_metrics: Mutex<BackendMetricSums>,
}

/// Prints the address of the backend metrics, which is the same for all the
/// recorders of a locality, rather than their contents: formatting the mutex
/// would lock it.
impl fmt::Debug for LocalityCounters {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LocalityCounters")
            .field("issued", &self.issued)
            .field("in_progress", &self.in_progress)
            .field("succeeded", &self.succeeded)
            .field("failed", &self.failed)
            .field("backend_metrics", &ptr::from_ref(&self.backend_metrics))
            .finish()
    }
}

impl LocalityCounters {
    fn record_finish(&self, outcome: CallOutcome) {
        match outcome {
            CallOutcome::Succeeded => self.succeeded.fetch_add(1, Relaxed),
            CallOutcome::Failed => self.failed.fetch_add(1, Relaxed),
        };
        self.in_progress.fetch_sub(1, Relaxed);
    }

    /// Returns the stats since the previous snapshot, and resets them, except
    /// for the number of calls in progress. Returns `None` if there is nothing
    /// to report.
    fn take_stats(&self, locality: &Locality) -> Option<UpstreamLocalityStats> {
        // The counters are read one at a time, not as a whole: a call recorded
        // concurrently may have its start and end in different reports. Each
        // start and end is still reported exactly once.
        let issued = self.issued.swap(0, Relaxed);
        let succeeded = self.succeeded.swap(0, Relaxed);
        let failed = self.failed.swap(0, Relaxed);
        let in_progress = self.in_progress.load(Relaxed);
        let metrics = lock(&self.backend_metrics).take_snapshot();
        if issued == 0 && succeeded == 0 && failed == 0 && in_progress == 0 && metrics.is_empty() {
            return None;
        }
        Some(UpstreamLocalityStats {
            locality: locality.clone(),
            total_successful_requests: succeeded,
            total_requests_in_progress: in_progress,
            total_error_requests: failed,
            total_issued_requests: issued,
            cpu_utilization: metrics.cpu_utilization,
            mem_utilization: metrics.mem_utilization,
            application_utilization: metrics.application_utilization,
            load_metric_stats: metrics.load_metric_stats,
        })
    }
}

/// Backend metrics recorded for a locality since the previous snapshot.
#[derive(Default)]
struct BackendMetricSums {
    cpu_utilization: MetricSum,
    mem_utilization: MetricSum,
    application_utilization: MetricSum,
    /// By key, without the `named_metrics.` prefix. Keys are kept across
    /// snapshots while they're recorded, so that recording them doesn't
    /// allocate.
    named_metrics: HashMap<String, MetricSum>,
}

impl BackendMetricSums {
    /// Returns the utilizations and named metrics recorded since the previous
    /// snapshot, and resets them. Removes the keys of named metrics that
    /// weren't recorded since then.
    fn take_snapshot(&mut self) -> BackendMetricsSnapshot {
        let mut load_metric_stats = Vec::new();
        self.named_metrics.retain(|key, sum| {
            if sum.count == 0 {
                return false;
            }
            let sum = mem::take(sum);
            load_metric_stats.push(EndpointLoadMetricStats {
                metric_name: format!("{}{key}", BackendMetricPropagation::NAMED_METRICS_PREFIX),
                num_requests_finished_with_metric: sum.count,
                total_metric_value: sum.total,
            });
            true
        });
        BackendMetricsSnapshot {
            cpu_utilization: mem::take(&mut self.cpu_utilization).into_stats(),
            mem_utilization: mem::take(&mut self.mem_utilization).into_stats(),
            application_utilization: mem::take(&mut self.application_utilization).into_stats(),
            load_metric_stats,
        }
    }
}

/// Backend metrics of a locality to report, from
/// [`BackendMetricSums::take_snapshot`].
struct BackendMetricsSnapshot {
    cpu_utilization: Option<UnnamedEndpointLoadMetricStats>,
    mem_utilization: Option<UnnamedEndpointLoadMetricStats>,
    application_utilization: Option<UnnamedEndpointLoadMetricStats>,
    load_metric_stats: Vec<EndpointLoadMetricStats>,
}

impl BackendMetricsSnapshot {
    fn is_empty(&self) -> bool {
        self.cpu_utilization.is_none()
            && self.mem_utilization.is_none()
            && self.application_utilization.is_none()
            && self.load_metric_stats.is_empty()
    }
}

/// Number and sum of the values reported for a backend metric.
#[derive(Default)]
struct MetricSum {
    count: u64,
    total: f64,
}

impl MetricSum {
    fn add(&mut self, value: f64) {
        self.count += 1;
        self.total += value;
    }

    /// Returns the stats to report, or `None` if nothing was recorded.
    fn into_stats(self) -> Option<UnnamedEndpointLoadMetricStats> {
        (self.count != 0).then_some(UnnamedEndpointLoadMetricStats {
            num_requests_finished_with_metric: self.count,
            total_metric_value: self.total,
        })
    }
}

/// Source of the current time. Replaced in tests.
pub(super) type Clock = Arc<dyn Fn() -> Instant + Send + Sync>;

/// All counters for one LRS server. Locked by [`LoadStore`] when getting a
/// recorder, and by [`LoadReporter`] while building a report or checking for
/// loads.
struct Registry {
    clusters: HashMap<ClusterKey, ClusterEntry>,
    /// Called while the registry is locked, so it must not block or lock.
    clock: Clock,
}

impl Registry {
    /// Returns the entry for the given cluster, creating it if needed.
    fn entry(&mut self, cluster_name: &str, eds_service_name: &str) -> &mut ClusterEntry {
        let key = ClusterKey {
            cluster_name: cluster_name.to_owned(),
            eds_service_name: eds_service_name.to_owned(),
        };
        let clock = &self.clock;
        self.clusters
            .entry(key)
            .or_insert_with(|| ClusterEntry::new(clock()))
    }

    /// See [`LoadReporter::take_reports`].
    fn take_reports(&mut self, selection: &ClusterSelection) -> Vec<ClusterStats> {
        let now = (self.clock)();
        let mut reports = Vec::new();
        self.clusters.retain(|key, entry| {
            // Take the interval, and reset it, before pruning, and even if
            // the stats aren't reported.
            let interval = now.saturating_duration_since(entry.last_report_at);
            entry.last_report_at = now;
            let stats = entry.take_report_and_prune(key, interval);
            let is_selected = match selection {
                ClusterSelection::All => true,
                ClusterSelection::Only(names) => names.contains(&key.cluster_name),
            };
            if is_selected {
                reports.extend(stats);
            }
            !entry.is_empty()
        });
        reports
    }
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct ClusterKey {
    cluster_name: String,
    eds_service_name: String,
}

struct ClusterEntry {
    cluster_level: Option<Arc<ClusterLevelCounters>>,
    localities: HashMap<Locality, Arc<LocalityCounters>>,
    /// Start of the interval covered by this cluster's next report: when the
    /// entry was created, then the time of the previous report.
    last_report_at: Instant,
}

impl ClusterEntry {
    fn new(now: Instant) -> Self {
        Self {
            cluster_level: None,
            localities: HashMap::new(),
            last_report_at: now,
        }
    }

    fn is_empty(&self) -> bool {
        self.cluster_level.is_none() && self.localities.is_empty()
    }

    /// Takes the stats of all the counters of this entry, and removes those
    /// with no recorders left. Returns `None` if there is nothing to report.
    ///
    /// Counters are removed only if this entry holds their only reference.
    /// New recorders are created only through the entry, which `&mut self`
    /// excludes, so nothing can be recorded on them after the final snapshot.
    fn take_report_and_prune(
        &mut self,
        key: &ClusterKey,
        interval: Duration,
    ) -> Option<ClusterStats> {
        let mut total_dropped_requests = 0;
        let mut dropped_requests = Vec::new();
        if let Some(counters) = &mut self.cluster_level {
            // Check for remaining recorders before the final snapshot: if
            // there are none, nothing can be recorded after the snapshot.
            let unique = Arc::get_mut(counters).is_some();
            (total_dropped_requests, dropped_requests) = counters.take_drops();
            if unique {
                self.cluster_level = None;
            }
        }
        let mut upstream_locality_stats = Vec::new();
        self.localities.retain(|locality, counters| {
            // Same order as above: check, snapshot, prune.
            let unique = Arc::get_mut(counters).is_some();
            if let Some(stats) = counters.take_stats(locality) {
                upstream_locality_stats.push(stats);
            }
            !unique
        });
        if total_dropped_requests == 0 && upstream_locality_stats.is_empty() {
            return None;
        }
        Some(ClusterStats {
            cluster_name: key.cluster_name.clone(),
            eds_service_name: key.eds_service_name.clone(),
            upstream_locality_stats,
            total_dropped_requests,
            dropped_requests,
            load_report_interval: interval,
        })
    }
}

/// Builds load reports for one LRS server, and tracks whether more loads can
/// be recorded.
///
/// Shared by the server's LRS worker, its entry in the [`ServerMap`], and all
/// its [`LoadStore`]s.
pub(super) struct LoadReporter {
    registry: Mutex<Registry>,
    /// Number of [`LoadStore`]s, including those held by recorders. No loads
    /// can be recorded while it's zero.
    stores: AtomicUsize,
    /// Notified when `stores` changes to or from zero.
    stores_changed: Notify,
}

/// Which clusters a report covers, from the LRS server's response.
pub(super) enum ClusterSelection {
    /// `send_all_clusters` was set.
    All,
    /// Only the clusters with these names, with any EDS service name.
    Only(HashSet<String>),
}

impl LoadReporter {
    /// Creates a reporter without `LoadStore`s, measuring time with `clock`.
    pub(super) fn new(clock: Clock) -> Self {
        Self {
            registry: Mutex::new(Registry {
                clusters: HashMap::new(),
                clock,
            }),
            stores: AtomicUsize::new(0),
            stores_changed: Notify::new(),
        }
    }

    /// Returns a new `LoadStore`, and counts it.
    ///
    /// Private, as the [`ServerMap`] must be locked if there are no other
    /// `LoadStore`s: see [`ServerMap::load_store`].
    fn new_store(self: &Arc<Self>) -> LoadStore {
        if self.stores.fetch_add(1, Relaxed) == 0 {
            self.stores_changed.notify_waiters();
        }
        LoadStore {
            reporter: self.clone(),
        }
    }

    /// Stops counting a `LoadStore` that is being dropped.
    fn remove_store(&self) {
        // `Release` pairs with the `Acquire` in `has_stores`, so that a worker
        // that sees no stores also sees all the loads recorded through them.
        if self.stores.fetch_sub(1, Release) == 1 {
            self.stores_changed.notify_waiters();
        }
    }

    /// Returns whether any `LoadStore`, recorder, or call tracker exists.
    pub(super) fn has_stores(&self) -> bool {
        self.stores.load(Acquire) != 0
    }

    /// Waits until no `LoadStore`, recorder, or call tracker exists.
    pub(super) async fn stores_dropped(&self) {
        loop {
            // Start listening before checking, so as not to miss the drop.
            let changed = self.stores_changed();
            if !self.has_stores() {
                return;
            }
            changed.await;
        }
    }

    /// Completes when the first `LoadStore` is created, or the last one is
    /// dropped, after this is called, even if it isn't polled until later. May
    /// also complete for a change just before the call, so check
    /// [`has_stores`](Self::has_stores) again after it.
    pub(super) fn stores_changed(&self) -> Notified<'_> {
        self.stores_changed.notified()
    }

    /// Returns whether there may be loads to report. Only meaningful if there
    /// are no `LoadStore`s: [`take_reports`](Self::take_reports) then removes
    /// every entry, so any that exist were added since, though their recorders
    /// may not have recorded anything.
    ///
    /// Relies on recorders dropping their counters before their `LoadStore`, so
    /// that `take_reports` doesn't see references to them after that.
    pub(super) fn has_loads(&self) -> bool {
        !lock(&self.registry).clusters.is_empty()
    }

    /// Takes the stats of every entry, and prunes them. Returns the stats of
    /// the selected clusters that have something to report.
    ///
    /// The stats of unselected clusters are discarded, so that if the LRS
    /// server asks for them later, their first report doesn't include loads
    /// from previous intervals.
    ///
    /// Only the worker should call this: the returned stats are lost if they
    /// aren't sent.
    pub(super) fn take_reports(&self, selection: &ClusterSelection) -> Vec<ClusterStats> {
        lock(&self.registry).take_reports(selection)
    }
}

/// The LRS servers with a running worker, by URI.
///
/// A server's first `LoadStore` is only created, and its entry is only removed
/// by a stopping worker, with the map locked. So a worker can't stop while a
/// `LoadStore` that relies on it is being created. Cloning a `LoadStore`
/// doesn't need the lock, as the original keeps the worker running.
#[derive(Default)]
pub(super) struct ServerMap(Mutex<HashMap<String, Arc<LoadReporter>>>);

impl ServerMap {
    /// Returns a new `LoadStore` for the server at `uri`.
    ///
    /// If the server had no entry, adds one that measures time with `clock`,
    /// and also returns its guard, with which the caller must start a worker.
    pub(super) fn load_store(
        self: &Arc<Self>,
        uri: &str,
        clock: &Clock,
    ) -> (LoadStore, Option<EntryGuard>) {
        let mut servers = lock(&self.0);
        if let Some(reporter) = servers.get(uri) {
            return (reporter.new_store(), None);
        }
        let reporter = Arc::new(LoadReporter::new(clock.clone()));
        let load_store = reporter.new_store();
        servers.insert(uri.to_owned(), reporter.clone());
        let entry_guard = EntryGuard {
            servers: self.clone(),
            uri: uri.to_owned(),
            reporter,
        };
        (load_store, Some(entry_guard))
    }
}

/// Held by a worker to remove its server's entry from the [`ServerMap`] when it
/// stops. Dropping it also removes the entry, so that a new worker can be
/// started even if this one panicked.
pub(super) struct EntryGuard {
    servers: Arc<ServerMap>,
    uri: String,
    reporter: Arc<LoadReporter>,
}

impl EntryGuard {
    /// Returns the server's reporter.
    pub(super) fn reporter(&self) -> &Arc<LoadReporter> {
        &self.reporter
    }

    /// Removes the entry if there are no `LoadStore`s, and no loads left to
    /// report unless `discard_loads` is set. Returns whether it was removed, in
    /// which case the worker must stop.
    #[must_use = "the worker must stop if the entry was removed"]
    pub(super) fn try_remove(&self, discard_loads: bool) -> bool {
        let mut servers = lock(&self.servers.0);
        // If there are no `LoadStore`s, one can only be created with `servers`
        // locked, and loads are only recorded through one, so neither can
        // appear after these checks.
        if self.reporter.has_stores() || (!discard_loads && self.reporter.has_loads()) {
            return false;
        }
        servers.remove(&self.uri);
        true
    }
}

impl Drop for EntryGuard {
    fn drop(&mut self) {
        let mut servers = lock(&self.servers.0);
        // After `try_remove`, the entry may already be that of a new worker.
        if let Some(reporter) = servers.get(&self.uri)
            && Arc::ptr_eq(reporter, &self.reporter)
        {
            servers.remove(&self.uri);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::thread;

    use super::*;

    /// A clock that only moves when told to.
    #[derive(Clone)]
    struct FakeClock(Arc<Mutex<Instant>>);

    impl FakeClock {
        fn new() -> Self {
            Self(Arc::new(Mutex::new(Instant::now())))
        }

        fn advance(&self, duration: Duration) {
            *lock(&self.0) += duration;
        }

        fn clock(&self) -> Clock {
            let now = self.0.clone();
            Arc::new(move || *lock(&now))
        }
    }

    fn new_reporter() -> (Arc<LoadReporter>, LoadStore, FakeClock) {
        let clock = FakeClock::new();
        let reporter = Arc::new(LoadReporter::new(clock.clock()));
        let store = reporter.new_store();
        (reporter, store, clock)
    }

    fn locality(region: &str) -> Locality {
        Locality {
            region: region.to_owned(),
            ..Default::default()
        }
    }

    /// Returns the stats of the given cluster in `reports`, which must exist.
    fn cluster<'a>(
        reports: &'a [ClusterStats],
        cluster_name: &str,
        eds_service_name: &str,
    ) -> &'a ClusterStats {
        reports
            .iter()
            .find(|s| s.cluster_name == cluster_name && s.eds_service_name == eds_service_name)
            .unwrap_or_else(|| panic!("no stats for {cluster_name}/{eds_service_name}"))
    }

    /// Returns the stats of the given locality in `stats`, which must exist.
    fn locality_stats<'a>(stats: &'a ClusterStats, region: &str) -> &'a UpstreamLocalityStats {
        stats
            .upstream_locality_stats
            .iter()
            .find(|s| s.locality.region == region)
            .unwrap_or_else(|| panic!("no stats for locality {region}"))
    }

    fn num_entries(reporter: &LoadReporter) -> usize {
        lock(&reporter.registry).clusters.len()
    }

    fn no_propagation() -> Arc<BackendMetricPropagation> {
        Arc::default()
    }

    fn only(cluster_names: &[&str]) -> ClusterSelection {
        ClusterSelection::Only(cluster_names.iter().map(|&name| name.to_owned()).collect())
    }

    fn propagation(specs: &[&str]) -> Arc<BackendMetricPropagation> {
        Arc::new(BackendMetricPropagation::from_metric_specs(specs))
    }

    fn unnamed(count: u64, total: f64) -> Option<UnnamedEndpointLoadMetricStats> {
        Some(UnnamedEndpointLoadMetricStats {
            num_requests_finished_with_metric: count,
            total_metric_value: total,
        })
    }

    fn named(name: &str, count: u64, total: f64) -> EndpointLoadMetricStats {
        EndpointLoadMetricStats {
            metric_name: name.to_owned(),
            num_requests_finished_with_metric: count,
            total_metric_value: total,
        }
    }

    #[test]
    fn records_call_counts() {
        let (reporter, store, _) = new_reporter();
        let stats = store.locality_stats("cluster", "eds", &locality("r1"), no_propagation());
        let clone = stats.clone();
        stats.start_call().finish(CallOutcome::Succeeded);
        clone.start_call().finish(CallOutcome::Failed);
        let in_flight = stats.start_call();

        let reports = reporter.take_reports(&ClusterSelection::All);
        assert_eq!(reports.len(), 1);
        let got = locality_stats(cluster(&reports, "cluster", "eds"), "r1");
        assert_eq!(got.total_issued_requests, 3);
        assert_eq!(got.total_successful_requests, 1);
        assert_eq!(got.total_error_requests, 1);
        assert_eq!(got.total_requests_in_progress, 1);

        // The in-progress count isn't reset, so it's reported again.
        let reports = reporter.take_reports(&ClusterSelection::All);
        let got = locality_stats(cluster(&reports, "cluster", "eds"), "r1");
        assert_eq!(got.total_issued_requests, 0);
        assert_eq!(got.total_requests_in_progress, 1);

        in_flight.finish(CallOutcome::Succeeded);
        let reports = reporter.take_reports(&ClusterSelection::All);
        let got = locality_stats(cluster(&reports, "cluster", "eds"), "r1");
        assert_eq!(got.total_successful_requests, 1);
        assert_eq!(got.total_requests_in_progress, 0);
    }

    #[test]
    fn dropped_tracker_records_failure() {
        let (reporter, store, _) = new_reporter();
        let stats = store.locality_stats("cluster", "eds", &locality("r1"), no_propagation());
        drop(stats.start_call());

        let reports = reporter.take_reports(&ClusterSelection::All);
        let got = locality_stats(cluster(&reports, "cluster", "eds"), "r1");
        assert_eq!(got.total_issued_requests, 1);
        assert_eq!(got.total_error_requests, 1);
        assert_eq!(got.total_requests_in_progress, 0);
        assert_eq!(got.cpu_utilization, None);
        assert!(got.load_metric_stats.is_empty());
    }

    #[test]
    fn records_no_metrics_without_propagation() {
        let (reporter, store, _) = new_reporter();
        let stats = store.locality_stats("cluster", "eds", &locality("r1"), no_propagation());
        // The named metrics aren't even iterated.
        let named_metrics = std::iter::from_fn(|| -> Option<(&str, f64)> {
            panic!("named metrics iterated without propagation")
        });
        stats.start_call().finish_with_metrics(
            CallOutcome::Succeeded,
            BackendMetrics::new()
                .with_cpu_utilization(0.5)
                .with_named_metrics(named_metrics),
        );

        let reports = reporter.take_reports(&ClusterSelection::All);
        let got = locality_stats(cluster(&reports, "cluster", "eds"), "r1");
        assert_eq!(got.total_successful_requests, 1);
        assert_eq!(got.cpu_utilization, None);
        assert_eq!(got.mem_utilization, None);
        assert_eq!(got.application_utilization, None);
        assert!(got.load_metric_stats.is_empty());
    }

    #[test]
    fn records_propagated_utilizations() {
        let (reporter, store, _) = new_reporter();
        let stats = store.locality_stats(
            "cluster",
            "eds",
            &locality("r1"),
            propagation(&["cpu_utilization", "application_utilization"]),
        );
        let metrics = BackendMetrics::new()
            .with_cpu_utilization(0.5)
            .with_mem_utilization(0.7)
            .with_application_utilization(0.25)
            .with_named_metrics([("a", 1.0)]);
        stats
            .start_call()
            .finish_with_metrics(CallOutcome::Succeeded, metrics);
        // Values of 0 are recorded too.
        stats
            .start_call()
            .finish_with_metrics(CallOutcome::Failed, BackendMetrics::new());

        let reports = reporter.take_reports(&ClusterSelection::All);
        let got = locality_stats(cluster(&reports, "cluster", "eds"), "r1");
        assert_eq!(got.cpu_utilization, unnamed(2, 0.5));
        assert_eq!(got.mem_utilization, None);
        assert_eq!(got.application_utilization, unnamed(2, 0.25));
        assert!(got.load_metric_stats.is_empty());

        // Metrics are reset by snapshots.
        stats.start_call().finish(CallOutcome::Succeeded);
        let reports = reporter.take_reports(&ClusterSelection::All);
        let got = locality_stats(cluster(&reports, "cluster", "eds"), "r1");
        assert_eq!(got.cpu_utilization, None);
        assert_eq!(got.application_utilization, None);
    }

    #[test]
    fn records_propagated_named_metrics() {
        let (reporter, store, _) = new_reporter();
        let some = store.locality_stats(
            "cluster",
            "eds",
            &locality("some"),
            propagation(&["named_metrics.a", "named_metrics.c"]),
        );
        let all = store.locality_stats(
            "cluster",
            "eds",
            &locality("all"),
            propagation(&["named_metrics.*"]),
        );
        for stats in [&some, &all] {
            stats.start_call().finish_with_metrics(
                CallOutcome::Succeeded,
                BackendMetrics::new()
                    .with_cpu_utilization(0.5)
                    .with_named_metrics([("b", 4.0), ("a", 1.0)]),
            );
            stats.start_call().finish_with_metrics(
                CallOutcome::Failed,
                BackendMetrics::new().with_named_metrics([("a", 2.5)]),
            );
        }

        let reports = reporter.take_reports(&ClusterSelection::All);
        let got = cluster(&reports, "cluster", "eds");
        let got_some = locality_stats(got, "some");
        assert_eq!(
            got_some.load_metric_stats,
            vec![named("named_metrics.a", 2, 3.5)]
        );
        assert_eq!(got_some.cpu_utilization, None);
        let got_all = locality_stats(got, "all");
        // Reports aren't in any particular order.
        let mut got_metrics = got_all.load_metric_stats.clone();
        got_metrics.sort_unstable_by(|a, b| a.metric_name.cmp(&b.metric_name));
        assert_eq!(
            got_metrics,
            vec![
                named("named_metrics.a", 2, 3.5),
                named("named_metrics.b", 1, 4.0),
            ]
        );
    }

    #[test]
    fn accepts_named_metrics_from_any_iterable() {
        let (reporter, store, _) = new_reporter();
        let stats = store.locality_stats(
            "cluster",
            "eds",
            &locality("r1"),
            propagation(&["named_metrics.*"]),
        );
        let hash_map = HashMap::from([("a".to_owned(), 1.0)]);
        stats.start_call().finish_with_metrics(
            CallOutcome::Succeeded,
            BackendMetrics::new().with_named_metrics(&hash_map),
        );
        let btree_map = std::collections::BTreeMap::from([("a", 1.0)]);
        stats.start_call().finish_with_metrics(
            CallOutcome::Succeeded,
            BackendMetrics::new().with_named_metrics(btree_map),
        );
        stats.start_call().finish_with_metrics(
            CallOutcome::Succeeded,
            BackendMetrics::new().with_named_metrics(vec![("a".to_owned(), 1.0)]),
        );
        stats.start_call().finish_with_metrics(
            CallOutcome::Succeeded,
            BackendMetrics::new().with_named_metrics([("a", 1.0)].iter().copied()),
        );
        stats.start_call().finish_with_metrics(
            CallOutcome::Succeeded,
            BackendMetrics::new()
                .with_named_metrics(hash_map.iter().map(|(k, v)| (k.as_str(), *v))),
        );

        let reports = reporter.take_reports(&ClusterSelection::All);
        let got = locality_stats(cluster(&reports, "cluster", "eds"), "r1");
        assert_eq!(
            got.load_metric_stats,
            vec![named("named_metrics.a", 5, 5.0)]
        );
    }

    #[test]
    fn filters_metrics_with_each_recorder_config() {
        let (reporter, store, _) = new_reporter();
        let cpu = store.locality_stats(
            "cluster",
            "eds",
            &locality("r1"),
            propagation(&["cpu_utilization"]),
        );
        let named_a = store.locality_stats(
            "cluster",
            "eds",
            &locality("r1"),
            propagation(&["named_metrics.a"]),
        );
        for stats in [&cpu, &named_a] {
            stats.start_call().finish_with_metrics(
                CallOutcome::Succeeded,
                BackendMetrics::new()
                    .with_cpu_utilization(0.5)
                    .with_named_metrics([("a", 1.0)]),
            );
        }

        // Both recorders share counters, but each recorded only what its
        // config allows.
        let reports = reporter.take_reports(&ClusterSelection::All);
        let got = cluster(&reports, "cluster", "eds");
        assert_eq!(got.upstream_locality_stats.len(), 1);
        let got = locality_stats(got, "r1");
        assert_eq!(got.total_successful_requests, 2);
        assert_eq!(got.cpu_utilization, unnamed(1, 0.5));
        assert_eq!(
            got.load_metric_stats,
            vec![named("named_metrics.a", 1, 1.0)]
        );
    }

    #[test]
    fn keeps_named_metric_keys_while_recorded() {
        let (reporter, store, _) = new_reporter();
        let stats = store.locality_stats(
            "cluster",
            "eds",
            &locality("r1"),
            propagation(&["named_metrics.*"]),
        );
        let has_key = |key: &str| {
            lock(&stats.recorder.counters.backend_metrics)
                .named_metrics
                .contains_key(key)
        };
        let record_a = || {
            stats.start_call().finish_with_metrics(
                CallOutcome::Succeeded,
                BackendMetrics::new().with_named_metrics([("a", 1.0)]),
            );
        };

        // A key recorded since the previous snapshot is kept, but reset.
        record_a();
        reporter.take_reports(&ClusterSelection::All);
        assert!(has_key("a"));
        record_a();
        let reports = reporter.take_reports(&ClusterSelection::All);
        let got = locality_stats(cluster(&reports, "cluster", "eds"), "r1");
        assert_eq!(
            got.load_metric_stats,
            vec![named("named_metrics.a", 1, 1.0)]
        );
        assert!(has_key("a"));

        // A key not recorded since the previous snapshot is removed.
        reporter.take_reports(&ClusterSelection::All);
        assert!(!has_key("a"));
    }

    #[test]
    fn records_drops() {
        let (reporter, store, _) = new_reporter();
        let stats = store.cluster_level_stats("cluster", "eds");
        stats.record_drop("lb");
        stats.record_drop("throttle");
        stats.clone().record_drop("lb");
        // An empty category is a category like any other.
        stats.record_drop("");
        stats.record_uncategorized_drop();

        let reports = reporter.take_reports(&ClusterSelection::All);
        let got = cluster(&reports, "cluster", "eds");
        assert_eq!(got.total_dropped_requests, 5);
        // Reports aren't in any particular order.
        let mut got_drops = got.dropped_requests.clone();
        got_drops.sort_unstable_by(|a, b| a.category.cmp(&b.category));
        assert_eq!(
            got_drops,
            vec![
                DroppedRequests {
                    category: "".to_owned(),
                    dropped_count: 1,
                },
                DroppedRequests {
                    category: "lb".to_owned(),
                    dropped_count: 2,
                },
                DroppedRequests {
                    category: "throttle".to_owned(),
                    dropped_count: 1,
                },
            ]
        );
        assert!(got.upstream_locality_stats.is_empty());

        // Drops are reset by snapshots.
        assert!(reporter.take_reports(&ClusterSelection::All).is_empty());
    }

    #[test]
    fn same_key_shares_counters() {
        let (reporter, store, _) = new_reporter();
        let s1 = store.locality_stats("cluster", "eds", &locality("r1"), no_propagation());
        let s2 = store.locality_stats("cluster", "eds", &locality("r1"), no_propagation());
        let other = store.locality_stats("cluster", "eds", &locality("r2"), no_propagation());
        s1.start_call().finish(CallOutcome::Succeeded);
        s2.start_call().finish(CallOutcome::Succeeded);
        other.start_call().finish(CallOutcome::Succeeded);
        let d1 = store.cluster_level_stats("cluster", "eds");
        let d2 = store.cluster_level_stats("cluster", "eds");
        d1.record_uncategorized_drop();
        d2.record_uncategorized_drop();

        let reports = reporter.take_reports(&ClusterSelection::All);
        assert_eq!(reports.len(), 1);
        let got = cluster(&reports, "cluster", "eds");
        assert_eq!(got.upstream_locality_stats.len(), 2);
        assert_eq!(locality_stats(got, "r1").total_issued_requests, 2);
        assert_eq!(locality_stats(got, "r2").total_issued_requests, 1);
        assert_eq!(got.total_dropped_requests, 2);
    }

    #[test]
    fn prunes_entries_without_recorders() {
        let (reporter, store, _) = new_reporter();
        let stats = store.locality_stats("cluster", "eds", &locality("r1"), no_propagation());
        let drops = store.cluster_level_stats("cluster", "eds");
        stats.start_call().finish(CallOutcome::Succeeded);
        drops.record_uncategorized_drop();
        drop(stats);
        drop(drops);
        assert_eq!(num_entries(&reporter), 1);

        // The final counts are reported once, and the entry is pruned.
        let reports = reporter.take_reports(&ClusterSelection::All);
        let got = cluster(&reports, "cluster", "eds");
        assert_eq!(locality_stats(got, "r1").total_successful_requests, 1);
        assert_eq!(got.total_dropped_requests, 1);
        assert_eq!(num_entries(&reporter), 0);
        assert!(reporter.take_reports(&ClusterSelection::All).is_empty());
    }

    #[test]
    fn does_not_prune_entries_with_calls_in_progress() {
        let (reporter, store, _) = new_reporter();
        let stats = store.locality_stats("cluster", "eds", &locality("r1"), no_propagation());
        let tracker = stats.start_call();
        drop(stats);

        let reports = reporter.take_reports(&ClusterSelection::All);
        let got = locality_stats(cluster(&reports, "cluster", "eds"), "r1");
        assert_eq!(got.total_requests_in_progress, 1);
        assert_eq!(num_entries(&reporter), 1);

        tracker.finish(CallOutcome::Succeeded);
        let reports = reporter.take_reports(&ClusterSelection::All);
        let got = locality_stats(cluster(&reports, "cluster", "eds"), "r1");
        assert_eq!(got.total_successful_requests, 1);
        assert_eq!(got.total_requests_in_progress, 0);
        assert_eq!(num_entries(&reporter), 0);
    }

    #[test]
    fn creates_fresh_counters_after_pruning() {
        let (reporter, store, _) = new_reporter();
        let stats = store.locality_stats("cluster", "eds", &locality("r1"), no_propagation());
        stats.start_call().finish(CallOutcome::Succeeded);
        drop(stats);
        reporter.take_reports(&ClusterSelection::All);
        assert_eq!(num_entries(&reporter), 0);

        let stats = store.locality_stats("cluster", "eds", &locality("r1"), no_propagation());
        stats.start_call().finish(CallOutcome::Failed);
        let reports = reporter.take_reports(&ClusterSelection::All);
        let got = locality_stats(cluster(&reports, "cluster", "eds"), "r1");
        assert_eq!(got.total_issued_requests, 1);
        assert_eq!(got.total_error_requests, 1);
        assert_eq!(got.total_successful_requests, 0);
    }

    /// Recorders keep working if the worker is gone, as when its task ends
    /// abnormally: the stores keep the reporter alive.
    #[test]
    fn recorders_work_after_worker_is_gone() {
        let (reporter, store, _) = new_reporter();
        let all = propagation(&["cpu_utilization", "named_metrics.*"]);
        let before = store.locality_stats("cluster", "eds", &locality("r1"), all.clone());
        // The worker's reference.
        drop(reporter);

        before.start_call().finish_with_metrics(
            CallOutcome::Succeeded,
            BackendMetrics::new()
                .with_cpu_utilization(0.5)
                .with_named_metrics([("a", 1.0)]),
        );
        let after = store.locality_stats("cluster", "eds", &locality("r1"), all);
        after.start_call().finish(CallOutcome::Failed);
        let drops = store.cluster_level_stats("cluster", "eds");
        drops.record_drop("lb");
        drops.record_uncategorized_drop();
    }

    #[test]
    fn reports_only_selected_clusters() {
        let (reporter, store, _) = new_reporter();
        let a1 = store.locality_stats("a", "eds1", &locality("r1"), no_propagation());
        let a2 = store.locality_stats("a", "eds2", &locality("r1"), no_propagation());
        let b = store.locality_stats("b", "eds1", &locality("r1"), no_propagation());
        for stats in [&a1, &a2, &b] {
            stats.start_call().finish(CallOutcome::Succeeded);
        }

        let reports = reporter.take_reports(&only(&["a"]));
        assert_eq!(reports.len(), 2);
        cluster(&reports, "a", "eds1");
        cluster(&reports, "a", "eds2");

        // The loads of "b" were discarded, rather than carried over.
        b.start_call().finish(CallOutcome::Failed);
        let reports = reporter.take_reports(&only(&["b"]));
        assert_eq!(reports.len(), 1);
        let got = locality_stats(cluster(&reports, "b", "eds1"), "r1");
        assert_eq!(got.total_issued_requests, 1);
        assert_eq!(got.total_successful_requests, 0);
        assert_eq!(got.total_error_requests, 1);

        // Entries of unselected clusters are pruned too.
        drop(b);
        reporter.take_reports(&only(&["a"]));
        assert_eq!(num_entries(&reporter), 2);
    }

    #[test]
    fn omits_empty_stats() {
        let (reporter, store, _) = new_reporter();
        let idle = store.locality_stats("idle", "eds", &locality("r1"), no_propagation());
        let _idle_drops = store.cluster_level_stats("idle", "eds");
        let busy = store.locality_stats("busy", "eds", &locality("busy"), no_propagation());
        let busy_idle = store.locality_stats("busy", "eds", &locality("idle"), no_propagation());
        let _tracker = busy.start_call();

        let reports = reporter.take_reports(&ClusterSelection::All);
        assert_eq!(reports.len(), 1);
        let got = cluster(&reports, "busy", "eds");
        assert_eq!(got.upstream_locality_stats.len(), 1);
        assert_eq!(locality_stats(got, "busy").total_requests_in_progress, 1);
        // Entries with recorders are kept, even with nothing to report.
        assert_eq!(num_entries(&reporter), 2);
        drop((idle, busy_idle));
    }

    #[test]
    fn measures_report_intervals() {
        let (reporter, store, clock) = new_reporter();
        clock.advance(Duration::from_secs(1));
        let a = store.locality_stats("a", "eds", &locality("r1"), no_propagation());
        let b = store.locality_stats("b", "eds", &locality("r1"), no_propagation());
        let record = |stats: &ClusterLocalityStats| {
            stats.start_call().finish(CallOutcome::Succeeded);
        };

        // The first interval starts when the entry is created.
        clock.advance(Duration::from_secs(2));
        record(&a);
        record(&b);
        let reports = reporter.take_reports(&ClusterSelection::All);
        assert_eq!(
            cluster(&reports, "a", "eds").load_report_interval,
            Duration::from_secs(2)
        );

        // Later ones start at the previous report, even if the cluster was
        // left out of it.
        clock.advance(Duration::from_secs(3));
        record(&a);
        record(&b);
        let reports = reporter.take_reports(&only(&["a"]));
        assert_eq!(
            cluster(&reports, "a", "eds").load_report_interval,
            Duration::from_secs(3)
        );
        clock.advance(Duration::from_secs(4));
        record(&b);
        let reports = reporter.take_reports(&ClusterSelection::All);
        assert_eq!(
            cluster(&reports, "b", "eds").load_report_interval,
            Duration::from_secs(4)
        );

        // An entry pruned by a report still gets its interval in it. "a" had
        // nothing to report in the previous report, which still reset it.
        clock.advance(Duration::from_secs(5));
        record(&a);
        drop(a);
        let reports = reporter.take_reports(&ClusterSelection::All);
        assert_eq!(
            cluster(&reports, "a", "eds").load_report_interval,
            Duration::from_secs(5)
        );
        assert_eq!(num_entries(&reporter), 1);
        drop(b);
    }

    /// Records calls and drops from many threads, while creating and dropping
    /// recorders, concurrently with reports. Checks that every count is
    /// reported exactly once.
    #[test]
    fn concurrent_recording_and_reporting() {
        const THREADS: u64 = 8;
        const ITERATIONS: u64 = 2000;
        let (reporter, store, _) = new_reporter();
        let mut issued = 0;
        let mut succeeded = 0;
        let mut dropped = 0;
        let mut add = |reports: Vec<ClusterStats>| {
            for stats in reports {
                dropped += stats.total_dropped_requests;
                for l in stats.upstream_locality_stats {
                    issued += l.total_issued_requests;
                    succeeded += l.total_successful_requests;
                }
            }
        };

        thread::scope(|scope| {
            let workers: Vec<_> = (0..THREADS)
                .map(|t| {
                    let store = store.clone();
                    scope.spawn(move || {
                        for i in 0..ITERATIONS {
                            // A few keys, shared across threads.
                            let region = format!("r{}", (t + i) % 3);
                            let stats = store.locality_stats(
                                "cluster",
                                "eds",
                                &locality(&region),
                                no_propagation(),
                            );
                            stats.start_call().finish(CallOutcome::Succeeded);
                            store
                                .cluster_level_stats("cluster", "eds")
                                .record_drop("lb");
                        }
                    })
                })
                .collect();
            while !workers.iter().all(|w| w.is_finished()) {
                add(reporter.take_reports(&ClusterSelection::All));
            }
        });
        add(reporter.take_reports(&ClusterSelection::All));

        assert_eq!(issued, THREADS * ITERATIONS);
        assert_eq!(succeeded, THREADS * ITERATIONS);
        assert_eq!(dropped, THREADS * ITERATIONS);
        assert_eq!(num_entries(&reporter), 0);
    }
}
