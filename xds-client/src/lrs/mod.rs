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

//! [Load Reporting Service](https://www.envoyproxy.io/docs/envoy/latest/api-v3/service/load_stats/v3/lrs.proto)
//! client.

use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::PoisonError;

use bytes::Bytes;

use crate::client::config::ServerConfig;
use crate::client::retry::RetryPolicy;
use crate::error::Result;
use crate::lrs::load_store::Clock;
use crate::lrs::load_store::LoadReporter;
use crate::lrs::load_store::ServerEntry;
use crate::lrs::message::LoadStatsRequest;
use crate::lrs::message::LoadStatsResponse;
use crate::lrs::worker::EntryGuard;
use crate::lrs::worker::ServerMap;
use crate::lrs::worker::WorkerConfig;
use crate::lrs::worker::spawn_worker;
use crate::message::Node;
use crate::runtime::Runtime;
use crate::transport::TransportBuilder;

mod backend_metrics;
mod load_store;
pub mod message;
mod worker;

pub use backend_metrics::BackendMetricPropagation;
pub use backend_metrics::BackendMetrics;
pub use load_store::CallOutcome;
pub use load_store::CallTracker;
pub use load_store::ClusterLevelStats;
pub use load_store::ClusterLocalityStats;
pub use load_store::LoadStore;

/// Trait for encoding/decoding LRS (Load Reporting Service) messages.
///
/// Implementations convert between the crate-owned message types
/// and their serialized wire format.
pub trait LrsCodec: Send + Sync + 'static {
    /// Encode a [`LoadStatsRequest`] to bytes.
    fn encode_load_stats_request(&self, request: &LoadStatsRequest<'_>) -> Result<Bytes>;

    /// Decode bytes into a [`LoadStatsResponse`].
    fn decode_load_stats_response(&self, bytes: Bytes) -> Result<LoadStatsResponse>;
}

/// Builder for [`LrsClient`], created with [`LrsClient::builder`].
#[derive(Debug)]
pub struct LrsClientBuilder<TB, C, R> {
    /// Identity of the client application reporting load to the LRS server.
    node: Node,

    /// Used to connect to the LRS server.
    transport_builder: Arc<TB>,

    /// Used to encode/decode LRS messages.
    codec: Arc<C>,

    /// Used to spawn background tasks, and measure time.
    runtime: R,

    /// Used to reconnect to LRS servers after stream failures.
    retry_policy: RetryPolicy,
}

impl<TB, C, R> LrsClientBuilder<TB, C, R>
where
    TB: TransportBuilder,
    C: LrsCodec,
    R: Runtime,
{
    fn new(node: Node, transport_builder: TB, codec: C, runtime: R) -> Self {
        Self {
            node,
            transport_builder: Arc::new(transport_builder),
            codec: Arc::new(codec),
            runtime,
            retry_policy: RetryPolicy::default(),
        }
    }

    /// Build the client.
    ///
    /// No background task is started until
    /// [`load_store`](LrsClient::load_store) is called.
    pub fn build(self) -> LrsClient {
        // Load report intervals are measured with the runtime's clock, like the
        // report timers.
        let runtime = self.runtime.clone();
        LrsClient {
            inner: Arc::new(LrsClientInner {
                servers: Arc::new(Mutex::new(HashMap::new())),
                clock: Arc::new(move || runtime.now()),
                spawner: Box::new(self),
            }),
        }
    }
}

/// Spawns workers, hiding the transport builder, codec, and runtime types from
/// [`LrsClient`].
trait SpawnWorker: Send + Sync {
    /// Spawns the worker for `server`, which owns its `entry_guard`.
    fn spawn(&self, server: &ServerConfig, entry_guard: EntryGuard);
}

impl<TB, C, R> SpawnWorker for LrsClientBuilder<TB, C, R>
where
    TB: TransportBuilder,
    C: LrsCodec,
    R: Runtime,
{
    fn spawn(&self, server: &ServerConfig, entry_guard: EntryGuard) {
        spawn_worker(WorkerConfig {
            server: server.clone(),
            node: self.node.clone(),
            transport_builder: self.transport_builder.clone(),
            codec: self.codec.clone(),
            runtime: self.runtime.clone(),
            retry_policy: self.retry_policy.clone(),
            entry_guard,
        });
    }
}

/// The LRS client.
///
/// Reports load to LRS servers on behalf of the client application. Cloning
/// this handle creates a new reference to the same client.
#[derive(Debug, Clone)]
pub struct LrsClient {
    inner: Arc<LrsClientInner>,
}

struct LrsClientInner {
    /// The servers with a running worker. Each worker removes its own entry
    /// when it stops.
    servers: Arc<ServerMap>,

    /// Measures load report intervals.
    clock: Clock,

    spawner: Box<dyn SpawnWorker>,
}

/// Prints only the address of the server map, which identifies the client,
/// rather than its contents: printing it would lock the mutex.
impl fmt::Debug for LrsClientInner {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LrsClientInner")
            .field("servers", &Arc::as_ptr(&self.servers))
            .finish()
    }
}

impl LrsClient {
    /// Create a new builder with the given node, transport builder, codec, and runtime.
    pub fn builder<TB, C, R>(
        node: Node,
        transport_builder: TB,
        codec: C,
        runtime: R,
    ) -> LrsClientBuilder<TB, C, R>
    where
        TB: TransportBuilder,
        C: LrsCodec,
        R: Runtime,
    {
        LrsClientBuilder::new(node, transport_builder, codec, runtime)
    }

    /// Returns a handle for recording loads reported to `server`.
    ///
    /// The first call for a server starts reporting to it, in a background
    /// task. Once every [`LoadStore`] for the server, and every recorder and
    /// call tracker created from them, has been dropped, the task sends any
    /// remaining loads and stops. It gives up on them after a few seconds if
    /// the server doesn't respond.
    pub fn load_store(&self, server: &ServerConfig) -> LoadStore {
        let (load_store, entry_guard) = {
            let mut servers = self
                .inner
                .servers
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            if let Some(entry) = servers.get_mut(server.uri()) {
                return entry.load_store();
            }
            let reporter = Arc::new(LoadReporter::new(self.inner.clock.clone()));
            let load_store = servers
                .entry(server.uri().to_owned())
                .or_insert(ServerEntry(reporter.clone()))
                .load_store();
            let entry_guard = EntryGuard {
                servers: self.inner.servers.clone(),
                uri: server.uri().to_owned(),
                reporter,
            };
            (load_store, entry_guard)
        };
        // Spawn without holding the lock: a runtime that is shutting down may
        // drop the worker right away, and dropping `entry_guard` locks
        // `servers`.
        self.inner.spawner.spawn(server, entry_guard);
        load_store
    }
}
