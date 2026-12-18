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
use std::ptr;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::PoisonError;
use std::sync::Weak;

use bytes::Bytes;
use tokio::sync::Mutex as AsyncMutex;

use crate::client::config::ServerConfig;
use crate::client::retry::RetryPolicy;
use crate::error::Result;
use crate::lrs::load_store::LoadStoreInner;
use crate::lrs::message::LoadStatsRequest;
use crate::lrs::message::LoadStatsResponse;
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

/// Builder for [`LrsClient`].
#[derive(Debug)]
pub struct LrsClientBuilder<TB, C, R> {
    /// Identity of the client application reporting load to the LRS server.
    node: Node,

    /// Used to connect to the LRS server.
    transport_builder: TB,

    /// Used to encode/decode LRS messages.
    codec: C,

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
    /// Create a new builder with the given node, transport builder, codec, and runtime.
    pub fn new(node: Node, transport_builder: TB, codec: C, runtime: R) -> Self {
        Self {
            node,
            transport_builder,
            codec,
            runtime,
            retry_policy: RetryPolicy::default(),
        }
    }

    /// Set the retry policy for reconnecting to LRS servers after stream
    /// failures.
    ///
    /// Defaults to [`RetryPolicy::default`] (gRFC A6).
    pub fn with_retry_policy(mut self, retry_policy: RetryPolicy) -> Self {
        self.retry_policy = retry_policy;
        self
    }

    /// Build the client.
    ///
    /// No background task is started until
    /// [`load_store`](LrsClient::load_store) is called.
    pub fn build(self) -> LrsClient {
        let Self {
            node,
            transport_builder,
            codec,
            runtime,
            retry_policy,
        } = self;
        let transport_builder = Arc::new(transport_builder);
        let codec = Arc::new(codec);
        let spawn = move |server: &ServerConfig, turn: Arc<AsyncMutex<()>>| {
            spawn_worker(WorkerConfig {
                server: server.clone(),
                node: node.clone(),
                transport_builder: transport_builder.clone(),
                codec: codec.clone(),
                runtime: runtime.clone(),
                retry_policy: retry_policy.clone(),
                turn,
            })
        };
        LrsClient {
            inner: Arc::new(LrsClientInner {
                workers: Mutex::new(HashMap::new()),
                spawn: Box::new(spawn),
            }),
        }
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

/// Entry for an LRS server in [`LrsClientInner::workers`].
struct WorkerEntry {
    /// The latest worker's `LoadStore`, if any strong handle remains.
    store: Weak<LoadStoreInner>,
    /// Shared per-server async mutex held by a worker while running and
    /// draining, so a replacement worker waits for a previous draining worker
    /// to finish before opening a new transport and stream.
    ///
    /// Stored as a `Weak` (every live worker holds an `Arc` clone) so it is
    /// freed once the last worker for this server exits. If a waiting worker is
    /// dropped before acquiring the lock, cancelling its wait lets it exit
    /// immediately while any subsequent worker still blocks behind the worker
    /// currently holding the lock.
    turn: Weak<AsyncMutex<()>>,
}

type SpawnWorker = Box<dyn Fn(&ServerConfig, Arc<AsyncMutex<()>>) -> LoadStore + Send + Sync>;

struct LrsClientInner {
    /// Active or draining workers, by server URI.
    workers: Mutex<HashMap<String, WorkerEntry>>,

    /// Spawns the worker for a server, and returns its first `LoadStore`.
    spawn: SpawnWorker,
}

/// Prints only the address of the worker map, which identifies the client,
/// rather than its contents: printing it would lock the mutex.
impl fmt::Debug for LrsClientInner {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LrsClientInner")
            .field("workers", &ptr::from_ref(&self.workers))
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
    /// task. Reporting stops after a final report once every [`LoadStore`]
    /// for the server, and every recorder and call tracker created from them,
    /// has been dropped.
    pub fn load_store(&self, server: &ServerConfig) -> LoadStore {
        let mut workers = self
            .inner
            .workers
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let existing_turn = match workers.get(server.uri()) {
            Some(entry) => {
                if let Some(load_store) = LoadStore::upgrade(&entry.store) {
                    return load_store;
                }
                entry.turn.upgrade()
            }
            None => None,
        };
        // Keep entries while a worker task is still alive (e.g. draining its
        // final report) so a new worker shares its `turn` mutex. Checking
        // `store` too guards against a runtime that drops the spawned future
        // without polling it while callers still hold the store.
        workers.retain(|_, entry| entry.store.strong_count() > 0 || entry.turn.strong_count() > 0);
        let turn = existing_turn.unwrap_or_default();
        let load_store = (self.inner.spawn)(server, turn.clone());
        workers.insert(
            server.uri().to_owned(),
            WorkerEntry {
                store: load_store.downgrade(),
                turn: Arc::downgrade(&turn),
            },
        );
        load_store
    }
}
