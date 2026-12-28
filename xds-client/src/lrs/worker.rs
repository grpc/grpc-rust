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

//! The LRS worker: one background task per LRS server, which reports the loads
//! recorded in its [`LoadReporter`] over a `StreamLoadStats` stream.
//!
//! The task owns the connection, its retries, and the stream I/O. All the
//! [`LoadStore`](crate::lrs::LoadStore)s for the server, and the recorders and
//! call trackers created from them, hold a lease on the reporter.
//!
//! When the last lease is dropped, the worker reports the remaining loads, and
//! stops. A `LoadStore` created before it has stopped uses the same worker and
//! counters, so there is never more than one stream per server, and no loads
//! are left behind with a previous worker.

use std::collections::HashMap;
use std::future::Future;
use std::future::pending;
use std::mem;
use std::pin::Pin;
use std::pin::pin;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::PoisonError;
use std::time::Duration;

use bytes::Bytes;

use crate::client::config::ServerConfig;
use crate::client::retry::Backoff;
use crate::client::retry::RetryPolicy;
use crate::error::Result;
use crate::lrs::LrsCodec;
use crate::lrs::load_store::ClusterSelection;
use crate::lrs::load_store::LoadReporter;
use crate::lrs::load_store::ServerEntry;
use crate::lrs::message::LoadStatsRequest;
use crate::lrs::message::LoadStatsResponse;
use crate::message::Node;
use crate::runtime::Runtime;
use crate::transport::Transport;
use crate::transport::TransportBuilder;
use crate::transport::TransportReceiver;
use crate::transport::TransportSender;

/// The gRPC method of the LRS stream.
const LRS_METHOD: &str = "/envoy.service.load_stats.v3.LoadReportingService/StreamLoadStats";

/// The shortest load reporting interval. Shorter intervals requested by the
/// server are raised to this.
const MIN_LOAD_REPORTING_INTERVAL: Duration = Duration::from_secs(1);

/// Client feature that lets the server set `send_all_clusters`.
const SEND_ALL_CLUSTERS_FEATURE: &str = "envoy.lrs.supports_send_all_clusters";

/// How long to wait for the server to end the stream after the final report,
/// before cancelling the stream anyway.
const FINAL_REPORT_TIMEOUT: Duration = Duration::from_secs(5);

/// How long to keep trying to get a config from the server after the last lease
/// is dropped, before discarding the remaining loads. They can't be reported
/// without a config, which says which clusters to report.
const FLUSH_TIMEOUT: Duration = Duration::from_secs(5);

/// The servers with a running worker, by URI.
pub(super) type ServerMap = Mutex<HashMap<String, ServerEntry>>;

/// Held by a worker to remove its server's [`ServerEntry`] from the
/// [`ServerMap`] when it stops. Dropping it also removes the entry, so that a
/// new worker can be started even if this one panicked.
pub(super) struct EntryGuard {
    pub(super) servers: Arc<ServerMap>,
    pub(super) uri: String,
    pub(super) reporter: Arc<LoadReporter>,
}

impl EntryGuard {
    /// Removes the entry if there are no leases, and no loads left to report
    /// unless `discard_loads` is set. Returns whether it was removed, in which
    /// case the worker must stop.
    #[must_use = "the worker must stop if the entry was removed"]
    fn try_remove(&self, discard_loads: bool) -> bool {
        let mut servers = self.servers.lock().unwrap_or_else(PoisonError::into_inner);
        // Leases are only created with `servers` locked, and loads are only
        // recorded with a lease, so neither can appear after these checks.
        if self.reporter.has_leases() || (!discard_loads && self.reporter.has_loads()) {
            return false;
        }
        servers.remove(&self.uri);
        true
    }

    /// Waits until there are no leases, and either no loads left to report or
    /// [`FLUSH_TIMEOUT`] has passed, then removes the entry. The worker must
    /// stop when this completes.
    async fn expired<R: Runtime>(&self, runtime: R) {
        let mut timed_out = false;
        // Leases can be created again until the entry is removed, so start over
        // whenever that happens.
        loop {
            self.reporter.leases_dropped().await;
            if self.try_remove(timed_out) {
                return;
            }
            timed_out = tokio::select! {
                biased;
                // The timeout restarts when the new lease is dropped.
                () = self.reporter.lease_created() => false,
                () = runtime.sleep(FLUSH_TIMEOUT) => true,
            };
        }
    }
}

impl Drop for EntryGuard {
    fn drop(&mut self) {
        let mut servers = self.servers.lock().unwrap_or_else(PoisonError::into_inner);
        // After `try_remove`, the entry may already be that of a new worker.
        if let Some(entry) = servers.get(&self.uri)
            && Arc::ptr_eq(&entry.0, &self.reporter)
        {
            servers.remove(&self.uri);
        }
    }
}

/// What a worker needs to run, from the [`LrsClient`](super::LrsClient).
pub(super) struct WorkerConfig<TB, C, R> {
    pub(super) server: ServerConfig,
    pub(super) node: Node,
    pub(super) transport_builder: Arc<TB>,
    pub(super) codec: Arc<C>,
    pub(super) runtime: R,
    pub(super) retry_policy: RetryPolicy,
    pub(super) entry_guard: EntryGuard,
}

/// Spawns the worker for `config.server`.
pub(super) fn spawn_worker<TB, C, R>(config: WorkerConfig<TB, C, R>)
where
    TB: TransportBuilder,
    C: LrsCodec,
    R: Runtime,
{
    let worker = LrsWorker {
        server: config.server,
        node: config.node,
        transport_builder: config.transport_builder,
        codec: config.codec,
        runtime: config.runtime.clone(),
        backoff: Backoff::new(config.retry_policy),
        reporter: config.entry_guard.reporter.clone(),
    };
    config.runtime.spawn(worker.run(config.entry_guard));
}

/// A pending report timer.
type ReportTimer = Pin<Box<dyn Future<Output = ()> + Send>>;

/// Why a `StreamLoadStats` stream ended.
enum StreamEnd {
    /// [`EntryGuard::expired`] completed; stop the worker.
    Expired,
    /// The last lease was dropped, and the remaining loads were reported.
    Flushed,
    /// The stream failed, ended, or received an invalid response; reconnect.
    Failed { saw_response: bool },
}

/// State of the single in-flight send slot in `run_stream`.
enum SendState<S> {
    /// No send is in flight; holds the stream sender ready for the next write.
    Idle(S),
    /// The initial `LoadStatsRequest`, or a periodic load report, is in flight.
    InFlight,
}

impl<S> SendState<S> {
    fn is_idle(&self) -> bool {
        matches!(self, Self::Idle(_))
    }
}

/// The background task reporting loads to one LRS server.
struct LrsWorker<TB, C, R> {
    server: ServerConfig,
    node: Node,
    transport_builder: Arc<TB>,
    codec: Arc<C>,
    runtime: R,
    backoff: Backoff,
    reporter: Arc<LoadReporter>,
}

/// What to report, how often, and when the next report is due, from a
/// `LoadStatsResponse`.
struct ReportConfig {
    clusters: ClusterSelection,
    interval: Duration,
    next_report_timer: ReportTimer,
}

impl ReportConfig {
    fn new<R: Runtime>(response: LoadStatsResponse, previous: Option<Self>, runtime: &R) -> Self {
        let clusters = if response.send_all_clusters {
            ClusterSelection::All
        } else {
            ClusterSelection::Only(response.clusters.into_iter().collect())
        };
        let interval = response
            .load_reporting_interval
            .max(MIN_LOAD_REPORTING_INTERVAL);
        // Restart the timer only if the interval changed. Other changes apply
        // from the next report.
        let next_report_timer = match previous {
            Some(current) if current.interval == interval => current.next_report_timer,
            _ => report_timer(runtime, interval),
        };
        Self {
            clusters,
            interval,
            next_report_timer,
        }
    }
}

impl<TB, C, R> LrsWorker<TB, C, R>
where
    TB: TransportBuilder,
    C: LrsCodec,
    R: Runtime,
{
    /// Connects and runs streams (reconnecting with backoff) until there are no
    /// leases, and the remaining loads were reported or [`FLUSH_TIMEOUT`] has
    /// passed.
    async fn run(mut self, entry_guard: EntryGuard) {
        let mut expired = pin!(entry_guard.expired(self.runtime.clone()));
        loop {
            let opened = tokio::select! {
                // Check `expired` first, so that a worker with nothing to do
                // doesn't open a transport.
                biased;
                () = &mut expired => return,
                res = async {
                    let transport = self.transport_builder.build(&self.server).await.ok()?;
                    let (tx, rx) = transport.new_stream(LRS_METHOD).await.ok()?;
                    Some((transport, tx, rx))
                } => res,
            };
            let saw_response = match opened {
                Some((_transport, tx, rx)) => match self.run_stream(tx, rx, expired.as_mut()).await
                {
                    StreamEnd::Expired => return,
                    StreamEnd::Flushed => {
                        if entry_guard.try_remove(false) {
                            return;
                        }
                        // A `LoadStore` was created in the meantime. It needs a
                        // new stream, as this one is half-closed.
                        self.backoff.reset();
                        continue;
                    }
                    StreamEnd::Failed { saw_response } => saw_response,
                },
                None => false,
            };
            if saw_response {
                self.backoff.reset();
            }
            tokio::select! {
                () = self.runtime.sleep(self.backoff.next_backoff()) => {}
                () = &mut expired => return,
            }
        }
    }

    /// Runs a single `StreamLoadStats` stream until it fails, or there are no
    /// leases.
    ///
    /// Without leases, first waits for a config, until `expired` completes.
    /// Then, finishes any in-flight report, sends any remaining loads,
    /// half-closes the stream, and waits up to [`FINAL_REPORT_TIMEOUT`] for the
    /// server to end it before cancelling. If no reports were sent on the
    /// stream, drops it right away instead.
    async fn run_stream(
        &mut self,
        stream_tx: <TB::Transport as Transport>::Sender,
        stream_rx: <TB::Transport as Transport>::Receiver,
        mut expired: Pin<&mut impl Future<Output = ()>>,
    ) -> StreamEnd {
        let initial =
            LoadStatsRequest::new(&self.node).with_client_features(&[SEND_ALL_CLUSTERS_FEATURE]);
        let Ok(initial_bytes) = self.codec.encode_load_stats_request(&initial) else {
            return StreamEnd::Failed {
                saw_response: false,
            };
        };

        // Keep both futures pinned across `select!` iterations so neither
        // `TransportSender::send` nor `TransportReceiver::recv` is cancelled
        // while still in use. Only one send is in flight at a time; because
        // `report_timer` is lazy and the timer arm is only polled while
        // `send_state` is `SendState::Idle`, the next report runs one interval
        // after the previous send completes instead of queuing unboundedly.
        let mut send_state = SendState::InFlight;
        let mut next_send = pin!(send_one(stream_tx, initial_bytes));
        let mut next_recv = pin!(recv_one(stream_rx));
        let mut config: Option<ReportConfig> = None;
        let mut last_report_was_empty = false;
        let mut sent_report = false;

        let config = loop {
            tokio::select! {
                res = &mut next_send, if !send_state.is_idle() => {
                    let Ok(tx) = res else {
                        return StreamEnd::Failed {
                            saw_response: config.is_some(),
                        };
                    };
                    send_state = SendState::Idle(tx);
                }
                (rx, msg) = &mut next_recv => {
                    let Ok(Some(bytes)) = msg else {
                        return StreamEnd::Failed {
                            saw_response: config.is_some(),
                        };
                    };
                    // An invalid response ends the stream.
                    let Ok(response) = self.codec.decode_load_stats_response(bytes) else {
                        return StreamEnd::Failed {
                            saw_response: config.is_some(),
                        };
                    };
                    config = Some(ReportConfig::new(response, config, &self.runtime));
                    next_recv.set(recv_one(rx));
                }
                () = wait_for(config.as_mut().map(|c| &mut c.next_report_timer)), if send_state.is_idle() => {
                    if let Some(config) = &mut config {
                        let Ok(report) = self.take_report(config, &mut last_report_was_empty) else {
                            return StreamEnd::Failed { saw_response: true };
                        };
                        if let Some(bytes) = report
                            && let SendState::Idle(tx) =
                                mem::replace(&mut send_state, SendState::InFlight)
                        {
                            next_send.set(send_one(tx, bytes));
                            sent_report = true;
                        }
                    }
                }
                // Without a config, wait for one until `expired`. With one,
                // start draining.
                () = &mut expired, if config.is_none() => return StreamEnd::Expired,
                () = self.reporter.leases_dropped(), if config.is_some() => {
                    if let Some(config) = config.take() {
                        break config;
                    }
                }
            }
        };

        let reports = self.reporter.take_reports(&config.clusters);
        let mut final_bytes = if reports.is_empty() {
            None
        } else {
            let request = LoadStatsRequest::new(&self.node).with_cluster_stats(&reports);
            self.codec.encode_load_stats_request(&request).ok()
        };
        if final_bytes.is_none() && !sent_report {
            return StreamEnd::Flushed;
        }
        let mut sending = true;
        if let SendState::Idle(tx) = send_state {
            if let Some(bytes) = final_bytes.take() {
                next_send.set(send_one(tx, bytes));
            } else {
                // The last periodic report may still be queued in the
                // transport, so half-close the stream rather than cancel it.
                drop(tx);
                sending = false;
            }
        }

        // Finish any in-flight send, write the final report if one is pending,
        // and drop `stream_tx` to half-close the stream. Keep reading until the
        // server ends it (or the timeout expires): dropping `stream_rx` earlier
        // may cancel the call and discard the report.
        let drain = async {
            loop {
                tokio::select! {
                    res = &mut next_send, if sending => {
                        let Ok(tx) = res else {
                            return;
                        };
                        if let Some(bytes) = final_bytes.take() {
                            next_send.set(send_one(tx, bytes));
                        } else {
                            // Drop `tx` to half-close the stream; stop polling
                            // `next_send` now that it has completed.
                            drop(tx);
                            sending = false;
                        }
                    }
                    (rx, msg) = &mut next_recv => {
                        if !matches!(msg, Ok(Some(_))) {
                            return;
                        }
                        next_recv.set(recv_one(rx));
                    }
                }
            }
        };
        tokio::select! {
            () = drain => {}
            () = self.runtime.sleep(FINAL_REPORT_TIMEOUT) => {}
        }
        StreamEnd::Flushed
    }

    /// Snapshots and encodes a load report, unless both this one and the
    /// previous one are empty, and schedules the next one.
    fn take_report(
        &self,
        config: &mut ReportConfig,
        last_report_was_empty: &mut bool,
    ) -> Result<Option<Bytes>> {
        let reports = self.reporter.take_reports(&config.clusters);
        let is_empty = reports.is_empty();
        let skip = is_empty && *last_report_was_empty;
        *last_report_was_empty = is_empty;
        let bytes = if skip {
            None
        } else {
            let request = LoadStatsRequest::new(&self.node).with_cluster_stats(&reports);
            Some(self.codec.encode_load_stats_request(&request)?)
        };
        config.next_report_timer = report_timer(&self.runtime, config.interval);
        Ok(bytes)
    }
}

/// Waits for `timer`, or forever if there's none.
async fn wait_for(timer: Option<&mut ReportTimer>) {
    match timer {
        Some(timer) => timer.await,
        None => pending().await,
    }
}

fn report_timer<R: Runtime>(runtime: &R, interval: Duration) -> ReportTimer {
    let runtime = runtime.clone();
    Box::pin(async move { runtime.sleep(interval).await })
}

/// Sends one item on `tx`, returning `tx` so a pinned send future can be
/// replaced in place without cancelling an in-flight call.
async fn send_one<S: TransportSender>(mut tx: S, bytes: Bytes) -> Result<S> {
    tx.send(bytes).await?;
    Ok(tx)
}

/// Receives one item from `rx`, returning `rx` so a pinned receive future can
/// be replaced in place without cancelling an in-flight call.
async fn recv_one<R: TransportReceiver>(mut rx: R) -> (R, Result<Option<Bytes>>) {
    let item = rx.recv().await;
    (rx, item)
}

// The tests encode and decode LRS messages with the prost codec, and run on
// the tokio runtime.
#[cfg(all(test, feature = "codegen-prost", feature = "rt-tokio"))]
mod tests {
    use envoy_types::pb::envoy::service::load_stats::v3 as load_stats;
    use envoy_types::pb::google::protobuf::Duration as ProtoDuration;
    use prost::Message;
    use tokio::sync::Semaphore;
    use tokio::sync::mpsc;
    use tokio::time::Instant;
    use tokio::time::sleep;
    use tokio::time::timeout;

    use super::*;
    use crate::codec::prost::ProstCodec;
    use crate::error::Error;
    use crate::lrs::BackendMetricPropagation;
    use crate::lrs::CallOutcome;
    use crate::lrs::LoadStore;
    use crate::lrs::LrsClient;
    use crate::message::Locality;
    use crate::runtime::tokio::TokioRuntime;
    use crate::transport::mock::MockReceiver;
    use crate::transport::mock::MockSender;
    use crate::transport::mock::MockServer;
    use crate::transport::mock::MockTransport;
    use crate::transport::mock::MockTransportBuilder;
    use crate::transport::mock::mock_transport;

    const SERVER: &str = "lrs.example.com";

    struct Harness {
        client: LrsClient,
        servers: mpsc::UnboundedReceiver<MockServer>,
    }

    impl Harness {
        fn new() -> Self {
            let (transport_builder, servers) = mock_transport();
            Self::with_transport(transport_builder, servers)
        }

        fn gated() -> (Self, Arc<Semaphore>, mpsc::UnboundedReceiver<()>) {
            let (inner, servers) = mock_transport();
            let permits = Arc::new(Semaphore::new(1));
            let (send_started_tx, send_started_rx) = mpsc::unbounded_channel();
            let builder = GatedTransportBuilder {
                inner,
                permits: permits.clone(),
                send_started: send_started_tx,
            };
            (
                Self::with_transport(builder, servers),
                permits,
                send_started_rx,
            )
        }

        fn with_transport(
            transport_builder: impl TransportBuilder,
            servers: mpsc::UnboundedReceiver<MockServer>,
        ) -> Self {
            let node = Node::new("test", "1.0").with_id("node-1");
            let mut builder = LrsClient::builder(node, transport_builder, ProstCodec, TokioRuntime);
            builder.retry_policy = RetryPolicy::default()
                .with_jitter(0.0)
                .expect("valid jitter");
            let client = builder.build();
            Self { client, servers }
        }

        fn load_store(&self, server: &str) -> LoadStore {
            self.client.load_store(&ServerConfig::new(server))
        }

        async fn next_stream(&mut self) -> MockServer {
            self.servers.recv().await.expect("a new stream")
        }

        /// Returns the next stream, after checking its initial request.
        async fn next_stream_with_initial_request(&mut self) -> MockServer {
            let mut server = self.next_stream().await;
            let request = self.next_request(&mut server).await;
            assert!(request.cluster_stats.is_empty());
            server
        }

        async fn next_request(&self, server: &mut MockServer) -> load_stats::LoadStatsRequest {
            let bytes = server.requests.recv().await.expect("a request");
            load_stats::LoadStatsRequest::decode(bytes).expect("a valid LoadStatsRequest")
        }

        fn respond(&self, server: &MockServer, response: load_stats::LoadStatsResponse) {
            let bytes = response.encode_to_vec().into();
            server.responses.send(Ok(Some(bytes))).unwrap();
        }
    }

    /// Fails if a request arrives within `duration`.
    async fn expect_no_request(server: &mut MockServer, duration: Duration) {
        let result = timeout(duration, server.requests.recv()).await;
        assert!(result.is_err(), "unexpected request: {result:?}");
    }

    /// Returns `duration` in its wire form.
    fn proto_duration(duration: Duration) -> ProtoDuration {
        ProtoDuration {
            seconds: duration.as_secs().try_into().unwrap(),
            nanos: duration.subsec_nanos().try_into().unwrap(),
        }
    }

    /// A response asking for the loads of the clusters named `names`, every
    /// `interval`.
    fn selected_clusters(interval: Duration, names: &[&str]) -> load_stats::LoadStatsResponse {
        load_stats::LoadStatsResponse {
            clusters: names.iter().map(|&name| name.to_owned()).collect(),
            load_reporting_interval: Some(proto_duration(interval)),
            ..Default::default()
        }
    }

    /// A response asking for the loads of all clusters, every `interval`.
    fn all_clusters(interval: Duration) -> load_stats::LoadStatsResponse {
        load_stats::LoadStatsResponse {
            send_all_clusters: true,
            ..selected_clusters(interval, &[])
        }
    }

    fn no_propagation() -> Arc<BackendMetricPropagation> {
        Arc::default()
    }

    fn record_call(store: &LoadStore, cluster: &str) {
        let locality = Locality::default();
        store
            .locality_stats(cluster, "eds", &locality, no_propagation())
            .start_call()
            .finish(CallOutcome::Succeeded);
    }

    fn cluster_names(request: &load_stats::LoadStatsRequest) -> Vec<&str> {
        let mut names: Vec<_> = request
            .cluster_stats
            .iter()
            .map(|s| s.cluster_name.as_str())
            .collect();
        names.sort_unstable();
        names
    }

    fn issued_calls(request: &load_stats::LoadStatsRequest) -> u64 {
        request
            .cluster_stats
            .iter()
            .flat_map(|s| &s.upstream_locality_stats)
            .map(|l| l.total_issued_requests)
            .sum()
    }

    #[tokio::test(start_paused = true)]
    async fn opens_lrs_stream_with_initial_request() {
        let mut harness = Harness::new();
        let _store = harness.load_store(SERVER);
        let mut server = harness.next_stream().await;
        assert_eq!(server.method, LRS_METHOD);

        let request = harness.next_request(&mut server).await;
        let node = request.node.expect("a node");
        assert_eq!(node.id, "node-1");
        assert_eq!(node.client_features, [SEND_ALL_CLUSTERS_FEATURE]);
        assert!(request.cluster_stats.is_empty());
    }

    #[tokio::test(start_paused = true)]
    async fn no_reports_before_first_response() {
        let mut harness = Harness::new();
        let store = harness.load_store(SERVER);
        let mut server = harness.next_stream_with_initial_request().await;
        record_call(&store, "a");
        expect_no_request(&mut server, Duration::from_secs(60)).await;
    }

    #[tokio::test(start_paused = true)]
    async fn reports_at_interval() {
        let mut harness = Harness::new();
        let store = harness.load_store(SERVER);
        let mut server = harness.next_stream_with_initial_request().await;
        record_call(&store, "a");

        let start = Instant::now();
        harness.respond(&server, all_clusters(Duration::from_secs(10)));
        let request = harness.next_request(&mut server).await;
        assert_eq!(start.elapsed(), Duration::from_secs(10));
        assert_eq!(cluster_names(&request), ["a"]);
        assert_eq!(issued_calls(&request), 1);
        assert_eq!(
            request.cluster_stats[0].load_report_interval,
            Some(proto_duration(Duration::from_secs(10)))
        );

        // The next report is due one interval later.
        record_call(&store, "a");
        record_call(&store, "a");
        let request = harness.next_request(&mut server).await;
        assert_eq!(start.elapsed(), Duration::from_secs(20));
        assert_eq!(issued_calls(&request), 2);
    }

    #[tokio::test(start_paused = true)]
    async fn reports_selected_clusters() {
        let mut harness = Harness::new();
        let store = harness.load_store(SERVER);
        let mut server = harness.next_stream_with_initial_request().await;
        record_call(&store, "a");
        record_call(&store, "b");
        record_call(&store, "c");

        let response = selected_clusters(Duration::from_secs(1), &["a", "c"]);
        harness.respond(&server, response);
        let request = harness.next_request(&mut server).await;
        assert_eq!(cluster_names(&request), ["a", "c"]);
    }

    #[tokio::test(start_paused = true)]
    async fn applies_later_responses() {
        let mut harness = Harness::new();
        let store = harness.load_store(SERVER);
        let mut server = harness.next_stream_with_initial_request().await;
        record_call(&store, "a");
        record_call(&store, "b");

        let start = Instant::now();
        harness.respond(&server, all_clusters(Duration::from_secs(10)));
        sleep(Duration::from_secs(5)).await;

        // A new interval restarts the timer from when it arrives, and new
        // clusters apply from the next report.
        let response = selected_clusters(Duration::from_secs(4), &["b"]);
        harness.respond(&server, response.clone());
        let request = harness.next_request(&mut server).await;
        assert_eq!(start.elapsed(), Duration::from_secs(9));
        assert_eq!(cluster_names(&request), ["b"]);

        // An identical response doesn't restart the timer.
        sleep(Duration::from_secs(2)).await;
        harness.respond(&server, response);
        record_call(&store, "b");
        let request = harness.next_request(&mut server).await;
        assert_eq!(start.elapsed(), Duration::from_secs(13));
        assert_eq!(cluster_names(&request), ["b"]);
    }

    #[tokio::test(start_paused = true)]
    async fn clamps_short_intervals() {
        for interval in [Duration::ZERO, Duration::from_millis(100)] {
            let mut harness = Harness::new();
            let _store = harness.load_store(SERVER);
            let mut server = harness.next_stream_with_initial_request().await;

            let start = Instant::now();
            harness.respond(&server, all_clusters(interval));
            harness.next_request(&mut server).await;
            assert_eq!(start.elapsed(), MIN_LOAD_REPORTING_INTERVAL, "{interval:?}");
        }
    }

    #[tokio::test(start_paused = true)]
    async fn skips_consecutive_empty_reports() {
        let mut harness = Harness::new();
        let store = harness.load_store(SERVER);
        let mut server = harness.next_stream_with_initial_request().await;

        let start = Instant::now();
        harness.respond(&server, all_clusters(Duration::from_secs(1)));
        // The first empty report is sent, so the server learns load is zero.
        let request = harness.next_request(&mut server).await;
        assert_eq!(start.elapsed(), Duration::from_secs(1));
        assert!(request.cluster_stats.is_empty());

        // The second one isn't.
        expect_no_request(&mut server, Duration::from_millis(1500)).await;

        // Reports resume once there is load.
        record_call(&store, "a");
        let request = harness.next_request(&mut server).await;
        assert_eq!(start.elapsed(), Duration::from_secs(3));
        assert_eq!(issued_calls(&request), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn closes_stream_on_invalid_response() {
        let mut harness = Harness::new();
        let _store = harness.load_store(SERVER);
        let mut server = harness.next_stream_with_initial_request().await;
        harness.respond(&server, all_clusters(Duration::from_secs(10)));

        // The stream is closed, without a report, and a new one is started
        // after the backoff.
        let start = Instant::now();
        server
            .responses
            .send(Ok(Some(Bytes::from_static(b"invalid"))))
            .unwrap();
        assert!(server.requests.recv().await.is_none());
        harness.next_stream_with_initial_request().await;
        assert_eq!(start.elapsed(), Duration::from_secs(1));
    }

    #[tokio::test(start_paused = true)]
    async fn reconnects_after_stream_failure() {
        let mut harness = Harness::new();
        let store = harness.load_store(SERVER);
        let mut server = harness.next_stream_with_initial_request().await;
        harness.respond(&server, all_clusters(Duration::from_secs(1)));
        harness.next_request(&mut server).await;

        // Loads recorded while disconnected are reported on the next stream.
        let start = Instant::now();
        server
            .responses
            .send(Err(Error::Connection("broken".into())))
            .unwrap();
        record_call(&store, "a");
        let mut server = harness.next_stream().await;
        // The stream saw a response, so the backoff was reset to 1s.
        assert_eq!(start.elapsed(), Duration::from_secs(1));
        let request = harness.next_request(&mut server).await;
        let node = request.node.expect("a node");
        assert_eq!(node.client_features, [SEND_ALL_CLUSTERS_FEATURE]);
        assert!(request.cluster_stats.is_empty());

        harness.respond(&server, all_clusters(Duration::from_secs(1)));
        let request = harness.next_request(&mut server).await;
        assert_eq!(issued_calls(&request), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn resets_backoff_only_after_valid_response() {
        let mut harness = Harness::new();
        let _store = harness.load_store(SERVER);
        let fail = |server: &MockServer| {
            server
                .responses
                .send(Err(Error::Connection("broken".into())))
                .unwrap();
        };

        // Streams without a valid response double the backoff. An invalid
        // response ends the stream, like an error.
        let server = harness.next_stream_with_initial_request().await;
        let start = Instant::now();
        fail(&server);
        let server = harness.next_stream_with_initial_request().await;
        assert_eq!(start.elapsed(), Duration::from_secs(1));
        let start = Instant::now();
        server
            .responses
            .send(Ok(Some(Bytes::from_static(b"invalid"))))
            .unwrap();
        let server = harness.next_stream_with_initial_request().await;
        assert_eq!(start.elapsed(), Duration::from_secs(2));

        // A valid response resets it.
        harness.respond(&server, all_clusters(Duration::from_secs(10)));
        let start = Instant::now();
        fail(&server);
        harness.next_stream_with_initial_request().await;
        assert_eq!(start.elapsed(), Duration::from_secs(1));
    }

    #[tokio::test(start_paused = true)]
    async fn sends_final_report_when_load_stores_dropped() {
        let mut harness = Harness::new();
        let store = harness.load_store(SERVER);
        let mut server = harness.next_stream_with_initial_request().await;
        harness.respond(&server, all_clusters(Duration::from_secs(10)));
        // Let the worker apply the response.
        sleep(Duration::from_secs(1)).await;
        record_call(&store, "a");

        // The loads are reported right away, rather than at the next
        // interval, and the stream is half-closed after that.
        let start = Instant::now();
        drop(store);
        let request = harness.next_request(&mut server).await;
        assert_eq!(start.elapsed(), Duration::ZERO);
        assert_eq!(issued_calls(&request), 1);
        assert!(server.requests.recv().await.is_none());
    }

    #[tokio::test(start_paused = true)]
    async fn closes_stream_right_away_if_nothing_was_reported() {
        let mut harness = Harness::new();
        let store = harness.load_store(SERVER);
        let mut server = harness.next_stream_with_initial_request().await;
        harness.respond(&server, all_clusters(Duration::from_secs(1)));
        // Let the worker apply the response without triggering the first report.
        sleep(Duration::from_millis(500)).await;

        // No empty final report is sent, and the stream is closed without
        // waiting for the server to end it.
        let start = Instant::now();
        drop(store);
        assert!(server.requests.recv().await.is_none());
        server.responses.closed().await;
        assert_eq!(start.elapsed(), Duration::ZERO);
    }

    #[tokio::test(start_paused = true)]
    async fn drains_periodic_report_when_load_stores_dropped() {
        let mut harness = Harness::new();
        let store = harness.load_store(SERVER);
        let mut server = harness.next_stream_with_initial_request().await;
        harness.respond(&server, all_clusters(Duration::from_secs(1)));
        record_call(&store, "a");
        let request = harness.next_request(&mut server).await;
        assert_eq!(issued_calls(&request), 1);

        // There are no new loads, so no final report is sent. The stream is
        // half-closed but not cancelled, which could discard the periodic
        // report if it was still queued in the transport.
        drop(store);
        assert!(server.requests.recv().await.is_none());
        sleep(Duration::from_secs(1)).await;
        assert!(!server.responses.is_closed(), "stream was cancelled");

        // It ends when the server ends it.
        let start = Instant::now();
        server.responses.send(Ok(None)).unwrap();
        server.responses.closed().await;
        assert_eq!(start.elapsed(), Duration::ZERO);
    }

    #[tokio::test(start_paused = true)]
    async fn reports_loads_of_store_dropped_before_connecting() {
        let mut harness = Harness::new();
        // The worker first runs after the store is dropped.
        record_call(&harness.load_store(SERVER), "a");

        let mut server = harness.next_stream_with_initial_request().await;
        harness.respond(&server, all_clusters(Duration::from_secs(10)));
        let request = harness.next_request(&mut server).await;
        assert_eq!(cluster_names(&request), ["a"]);
        assert!(server.requests.recv().await.is_none());
    }

    #[tokio::test(start_paused = true)]
    async fn reports_loads_of_store_dropped_before_first_response() {
        let mut harness = Harness::new();
        let store = harness.load_store(SERVER);
        let mut server = harness.next_stream_with_initial_request().await;
        record_call(&store, "a");
        drop(store);
        sleep(Duration::from_secs(1)).await;

        // The final report is sent as soon as the server responds.
        let start = Instant::now();
        harness.respond(&server, all_clusters(Duration::from_secs(10)));
        let request = harness.next_request(&mut server).await;
        assert_eq!(start.elapsed(), Duration::ZERO);
        assert_eq!(cluster_names(&request), ["a"]);
        assert!(server.requests.recv().await.is_none());
    }

    #[tokio::test(start_paused = true)]
    async fn reports_loads_of_store_dropped_during_backoff() {
        let mut harness = Harness::new();
        let store = harness.load_store(SERVER);
        let server = harness.next_stream_with_initial_request().await;
        server
            .responses
            .send(Err(Error::Connection("broken".into())))
            .unwrap();
        sleep(Duration::from_millis(100)).await;
        record_call(&store, "a");
        drop(store);

        let mut server = harness.next_stream_with_initial_request().await;
        harness.respond(&server, all_clusters(Duration::from_secs(10)));
        let request = harness.next_request(&mut server).await;
        assert_eq!(cluster_names(&request), ["a"]);
    }

    #[tokio::test(start_paused = true)]
    async fn discards_loads_if_server_does_not_respond() {
        let mut harness = Harness::new();
        let store = harness.load_store(SERVER);
        let mut server = harness.next_stream_with_initial_request().await;
        record_call(&store, "a");
        let start = Instant::now();
        drop(store);
        assert!(server.requests.recv().await.is_none());
        assert_eq!(start.elapsed(), FLUSH_TIMEOUT);

        // The worker stopped, so a new store starts another, without the
        // discarded loads.
        let store = harness.load_store(SERVER);
        record_call(&store, "b");
        let mut server = harness.next_stream_with_initial_request().await;
        harness.respond(&server, all_clusters(Duration::from_secs(1)));
        let request = harness.next_request(&mut server).await;
        assert_eq!(cluster_names(&request), ["b"]);
    }

    #[tokio::test(start_paused = true)]
    async fn new_store_restarts_flush_timeout() {
        let mut harness = Harness::new();
        let mut server = {
            let store = harness.load_store(SERVER);
            record_call(&store, "a");
            harness.next_stream_with_initial_request().await
        };
        sleep(FLUSH_TIMEOUT - Duration::from_secs(1)).await;
        record_call(&harness.load_store(SERVER), "b");
        sleep(FLUSH_TIMEOUT - Duration::from_secs(1)).await;

        // The same stream is still open, and reports the loads of both.
        harness.respond(&server, all_clusters(Duration::from_secs(10)));
        let request = harness.next_request(&mut server).await;
        assert_eq!(cluster_names(&request), ["a", "b"]);
    }

    #[tokio::test(start_paused = true)]
    async fn reports_calls_finishing_after_load_stores_dropped() {
        let mut harness = Harness::new();
        let store = harness.load_store(SERVER);
        let mut server = harness.next_stream_with_initial_request().await;
        harness.respond(&server, all_clusters(Duration::from_secs(1)));
        let tracker = store
            .locality_stats("a", "eds", &Locality::default(), no_propagation())
            .start_call();
        drop(store);

        // The call in progress keeps reporting running.
        let request = harness.next_request(&mut server).await;
        let locality = &request.cluster_stats[0].upstream_locality_stats[0];
        assert_eq!(locality.total_requests_in_progress, 1);

        // Its end is in the final report.
        tracker.finish(CallOutcome::Succeeded);
        let request = harness.next_request(&mut server).await;
        let locality = &request.cluster_stats[0].upstream_locality_stats[0];
        assert_eq!(locality.total_successful_requests, 1);
        assert_eq!(locality.total_requests_in_progress, 0);
        assert!(server.requests.recv().await.is_none());
    }

    #[tokio::test(start_paused = true)]
    async fn final_report_waits_for_server_to_end_stream() {
        let mut harness = Harness::new();
        let store = harness.load_store(SERVER);
        let mut server = harness.next_stream_with_initial_request().await;
        harness.respond(&server, all_clusters(Duration::from_secs(10)));
        sleep(Duration::from_secs(1)).await;
        record_call(&store, "a");

        drop(store);
        harness.next_request(&mut server).await;
        // The stream is half-closed after the final report, but not
        // cancelled, which could discard the report: it's still read.
        assert!(server.requests.recv().await.is_none());
        assert!(!server.responses.is_closed(), "stream was cancelled");

        // It ends when the server ends it.
        let start = Instant::now();
        server.responses.send(Ok(None)).unwrap();
        server.responses.closed().await;
        assert_eq!(start.elapsed(), Duration::ZERO);
    }

    #[tokio::test(start_paused = true)]
    async fn final_report_cancels_stream_after_timeout() {
        let mut harness = Harness::new();
        let store = harness.load_store(SERVER);
        let mut server = harness.next_stream_with_initial_request().await;
        harness.respond(&server, all_clusters(Duration::from_secs(10)));
        sleep(Duration::from_secs(1)).await;
        record_call(&store, "a");

        // If the server doesn't end the stream after the final report, the
        // stream is cancelled.
        let start = Instant::now();
        drop(store);
        harness.next_request(&mut server).await;
        server.responses.closed().await;
        assert_eq!(start.elapsed(), FINAL_REPORT_TIMEOUT);
    }

    #[tokio::test(start_paused = true)]
    async fn final_report_written_despite_response_after_load_stores_dropped() {
        let mut harness = Harness::new();
        let store = harness.load_store(SERVER);
        let mut server = harness.next_stream_with_initial_request().await;
        harness.respond(&server, all_clusters(Duration::from_secs(10)));
        sleep(Duration::from_secs(1)).await;
        record_call(&store, "a");

        // A response that the stopping worker can't handle doesn't end the
        // stream before the final report is written.
        harness.respond(&server, all_clusters(Duration::from_secs(10)));
        drop(store);
        let request = harness.next_request(&mut server).await;
        assert_eq!(issued_calls(&request), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn stops_when_load_stores_dropped() {
        let mut harness = Harness::new();
        let store = harness.load_store(SERVER);
        let clone = store.clone();
        let mut server = harness.next_stream_with_initial_request().await;

        drop(store);
        expect_no_request(&mut server, Duration::from_secs(10)).await;
        drop(clone);
        let closed = timeout(Duration::from_secs(10), server.requests.recv()).await;
        assert!(matches!(closed, Ok(None)), "stream still open: {closed:?}");
    }

    #[tokio::test(start_paused = true)]
    async fn shares_worker_per_server() {
        let mut harness = Harness::new();
        let first = harness.load_store(SERVER);
        let second = harness.load_store(SERVER);
        let mut server = harness.next_stream_with_initial_request().await;
        let other = timeout(Duration::from_secs(10), harness.servers.recv()).await;
        assert!(other.is_err(), "a second stream was opened");

        record_call(&first, "a");
        record_call(&second, "a");
        harness.respond(&server, all_clusters(Duration::from_secs(1)));
        let request = harness.next_request(&mut server).await;
        assert_eq!(issued_calls(&request), 2);
    }

    #[tokio::test(start_paused = true)]
    async fn shares_worker_kept_alive_by_recorders() {
        let mut harness = Harness::new();
        let store = harness.load_store(SERVER);
        let _recorder = store.cluster_level_stats("a", "eds");
        // Keep the stream open.
        let _server = harness.next_stream_with_initial_request().await;
        drop(store);

        // The recorder keeps the worker running, so it is reused.
        let _store = harness.load_store(SERVER);
        let other = timeout(Duration::from_secs(10), harness.servers.recv()).await;
        assert!(other.is_err(), "a second stream was opened");
    }

    #[tokio::test(start_paused = true)]
    async fn separate_workers_per_server() {
        let mut harness = Harness::new();
        let _first = harness.load_store("lrs1.example.com");
        let _second = harness.load_store("lrs2.example.com");
        harness.next_stream_with_initial_request().await;
        harness.next_stream_with_initial_request().await;
    }

    #[tokio::test(start_paused = true)]
    async fn restarts_worker_after_load_stores_dropped() {
        let mut harness = Harness::new();
        let store = harness.load_store(SERVER);
        let mut server = harness.next_stream_with_initial_request().await;
        drop(store);
        assert!(server.requests.recv().await.is_none());

        let _store = harness.load_store(SERVER);
        harness.next_stream_with_initial_request().await;
    }

    #[tokio::test(start_paused = true)]
    async fn reports_loads_recorded_while_draining_on_new_stream() {
        let mut harness = Harness::new();
        let store1 = harness.load_store(SERVER);
        let mut server1 = harness.next_stream_with_initial_request().await;
        harness.respond(&server1, all_clusters(Duration::from_secs(10)));
        sleep(Duration::from_secs(1)).await;
        record_call(&store1, "a");

        // Drop `store1` and keep `server1` open so the worker stays in drain.
        drop(store1);
        let final_report = harness.next_request(&mut server1).await;
        assert_eq!(issued_calls(&final_report), 1);
        assert!(server1.requests.recv().await.is_none());

        // Stores created while draining don't open a second stream.
        for cluster in ["b", "c"] {
            record_call(&harness.load_store(SERVER), cluster);
            assert!(
                timeout(Duration::from_secs(1), harness.servers.recv())
                    .await
                    .is_err(),
                "a stream was opened while another was draining"
            );
        }

        // Once the first stream ends, a single new one is opened right away. It
        // reports the loads of both stores, though they were dropped already.
        let start = Instant::now();
        server1.responses.send(Ok(None)).unwrap();
        let mut server2 = harness.next_stream_with_initial_request().await;
        assert_eq!(start.elapsed(), Duration::ZERO);
        assert!(server1.responses.is_closed());
        harness.respond(&server2, all_clusters(Duration::from_secs(10)));
        let request = harness.next_request(&mut server2).await;
        assert_eq!(cluster_names(&request), ["b", "c"]);
        assert_eq!(issued_calls(&request), 2);

        // The worker then stops.
        assert!(server2.requests.recv().await.is_none());
        server2.responses.send(Ok(None)).unwrap();
        let other = timeout(Duration::from_secs(10), harness.servers.recv()).await;
        assert!(other.is_err(), "another stream was opened");
    }

    #[tokio::test(start_paused = true)]
    async fn keeps_reporting_for_store_created_while_draining() {
        let mut harness = Harness::new();
        let store = harness.load_store(SERVER);
        let mut server = harness.next_stream_with_initial_request().await;
        harness.respond(&server, all_clusters(Duration::from_secs(1)));
        record_call(&store, "a");
        harness.next_request(&mut server).await;
        drop(store);
        assert!(server.requests.recv().await.is_none());

        let store = harness.load_store(SERVER);
        server.responses.send(Ok(None)).unwrap();
        let mut server = harness.next_stream_with_initial_request().await;
        harness.respond(&server, all_clusters(Duration::from_secs(1)));
        for _ in 0..2 {
            record_call(&store, "b");
            let request = harness.next_request(&mut server).await;
            assert_eq!(cluster_names(&request), ["b"]);
            assert_eq!(issued_calls(&request), 1);
        }
    }

    /// Creates and drops short-lived stores from many threads, so that some are
    /// created just as the worker stops. Checks that every load is reported
    /// exactly once, and that streams don't overlap.
    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn reports_all_loads_of_concurrent_short_lived_stores() {
        const TASKS: u64 = 8;
        const ITERATIONS: u64 = 500;
        let mut harness = Harness::new();
        let tasks: Vec<_> = (0..TASKS)
            .map(|_| {
                let client = harness.client.clone();
                tokio::spawn(async move {
                    for _ in 0..ITERATIONS {
                        record_call(&client.load_store(&ServerConfig::new(SERVER)), "a");
                        tokio::task::yield_now().await;
                    }
                })
            })
            .collect();

        let mut issued = 0;
        while issued < TASKS * ITERATIONS {
            let mut server = timeout(Duration::from_secs(10), harness.next_stream())
                .await
                .expect("some loads were lost");
            harness.next_request(&mut server).await;
            harness.respond(&server, all_clusters(Duration::from_secs(1)));
            while let Some(bytes) = server.requests.recv().await {
                issued += issued_calls(&load_stats::LoadStatsRequest::decode(bytes).unwrap());
            }
            assert!(harness.servers.is_empty(), "streams overlap");
            server.responses.send(Ok(None)).unwrap();
        }
        assert_eq!(issued, TASKS * ITERATIONS);
        for task in tasks {
            task.await.unwrap();
        }
    }

    struct GatedTransportBuilder {
        inner: MockTransportBuilder,
        permits: Arc<Semaphore>,
        send_started: mpsc::UnboundedSender<()>,
    }

    struct GatedTransport {
        inner: MockTransport,
        permits: Arc<Semaphore>,
        send_started: mpsc::UnboundedSender<()>,
    }

    struct GatedSender {
        inner: MockSender,
        permits: Arc<Semaphore>,
        send_started: mpsc::UnboundedSender<()>,
    }

    impl TransportBuilder for GatedTransportBuilder {
        type Transport = GatedTransport;

        async fn build(&self, server: &ServerConfig) -> Result<Self::Transport> {
            Ok(GatedTransport {
                inner: self.inner.build(server).await?,
                permits: self.permits.clone(),
                send_started: self.send_started.clone(),
            })
        }
    }

    impl Transport for GatedTransport {
        type Sender = GatedSender;
        type Receiver = MockReceiver;

        async fn new_stream(&self, method: &'static str) -> Result<(Self::Sender, Self::Receiver)> {
            let (tx, rx) = self.inner.new_stream(method).await?;
            Ok((
                GatedSender {
                    inner: tx,
                    permits: self.permits.clone(),
                    send_started: self.send_started.clone(),
                },
                rx,
            ))
        }
    }

    impl TransportSender for GatedSender {
        async fn send(&mut self, request: Bytes) -> Result<()> {
            let _ = self.send_started.send(());
            self.permits.acquire().await.unwrap().forget();
            self.inner.send(request).await
        }
    }

    #[tokio::test(start_paused = true)]
    async fn flushes_in_flight_report_on_shutdown() {
        let (mut harness, permits, mut send_started) = Harness::gated();
        let store = harness.load_store(SERVER);
        let mut server = harness.next_stream_with_initial_request().await;
        send_started.recv().await.unwrap();

        harness.respond(&server, all_clusters(Duration::from_secs(1)));
        record_call(&store, "a");
        // Wait until the periodic report is blocked inside `send`.
        send_started.recv().await.unwrap();

        // Drop the store with no new load and let the worker observe shutdown
        // while `send` is still blocked; the in-flight report is still flushed
        // and the stream is half-closed rather than cancelled.
        drop(store);
        tokio::task::yield_now().await;
        permits.add_permits(1);
        let request = harness.next_request(&mut server).await;
        assert_eq!(cluster_names(&request), ["a"]);
        assert_eq!(issued_calls(&request), 1);
        assert!(server.requests.recv().await.is_none());
        assert!(!server.responses.is_closed());

        server.responses.send(Ok(None)).unwrap();
        server.responses.closed().await;
    }

    #[tokio::test(start_paused = true)]
    async fn flushes_in_flight_and_final_report_on_shutdown() {
        let (mut harness, permits, mut send_started) = Harness::gated();
        let store = harness.load_store(SERVER);
        let mut server = harness.next_stream_with_initial_request().await;
        send_started.recv().await.unwrap();

        harness.respond(&server, all_clusters(Duration::from_secs(1)));
        record_call(&store, "a");
        send_started.recv().await.unwrap();

        // Record new load while the periodic report is blocked, then shut down
        // and let the worker enter drain before releasing the sends.
        record_call(&store, "b");
        drop(store);
        tokio::task::yield_now().await;
        permits.add_permits(2);

        let first = harness.next_request(&mut server).await;
        assert_eq!(cluster_names(&first), ["a"]);
        assert_eq!(issued_calls(&first), 1);
        let second = harness.next_request(&mut server).await;
        assert_eq!(cluster_names(&second), ["b"]);
        assert_eq!(issued_calls(&second), 1);
        assert!(server.requests.recv().await.is_none());

        server.responses.send(Ok(None)).unwrap();
        server.responses.closed().await;
    }

    #[tokio::test(start_paused = true)]
    async fn does_not_queue_reports_while_send_is_blocked() {
        let (mut harness, permits, mut send_started) = Harness::gated();
        let store = harness.load_store(SERVER);
        let mut server = harness.next_stream_with_initial_request().await;
        send_started.recv().await.unwrap();

        let start = Instant::now();
        harness.respond(&server, all_clusters(Duration::from_secs(1)));
        record_call(&store, "a");
        send_started.recv().await.unwrap();
        assert_eq!(start.elapsed(), Duration::from_secs(1));

        // Multiple reporting intervals pass while the first report is blocked.
        for _ in 0..3 {
            sleep(Duration::from_secs(1)).await;
            record_call(&store, "b");
        }
        sleep(Duration::from_secs(2)).await;
        assert!(send_started.try_recv().is_err());

        // Completing the first send at t=6s starts the 1s timer for the next
        // report, which fires at t=7s with all three calls combined.
        permits.add_permits(1);
        let first = harness.next_request(&mut server).await;
        assert_eq!(cluster_names(&first), ["a"]);
        assert_eq!(issued_calls(&first), 1);

        send_started.recv().await.unwrap();
        assert_eq!(start.elapsed(), Duration::from_secs(7));
        permits.add_permits(2);
        let second = harness.next_request(&mut server).await;
        assert_eq!(cluster_names(&second), ["b"]);
        assert_eq!(issued_calls(&second), 3);
        expect_no_request(&mut server, Duration::from_millis(500)).await;
        assert!(send_started.try_recv().is_err());
    }
}
