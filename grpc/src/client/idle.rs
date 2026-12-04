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

//! Channel idleness: tracks active calls and drops the channel's active state
//! after it has had no calls for a configurable amount of time.

use std::sync::Arc;
use std::sync::Weak;
use std::sync::atomic::AtomicI64;
use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering::SeqCst;
use std::time::Duration;
use std::time::Instant;

use arc_swap::ArcSwapOption;
use parking_lot::Mutex;

use crate::client::RecvStream;
use crate::client::ResponseStreamItem;
use crate::core::RecvMessage;
use crate::rt::BoxedTaskHandle;
use crate::rt::GrpcRuntime;

/// Added to [`IdleManager::calls`] while the channel is idle.  Any call that
/// increments the counter and observes a negative value knows the channel is
/// idle (or entering idle) and must take the slow path to exit idle.
const IDLE: i64 = i64::MIN;

/// Owns the active state (`T`) of a channel, creating it on demand and dropping
/// it after the channel has had no calls for `idle_timeout`.
///
/// The channel is idle iff the active state is `None`.  Reads of the active
/// state are lock-free.  Entering and exiting idle are serialized by `writer`;
/// the active state can only be modified while holding it, which the type
/// system enforces since `current` is private to this module.
///
/// Calls are counted in `calls`, which also encodes idleness via the [`IDLE`]
/// sentinel so that a starting call and the idle timer agree, with a single
/// atomic operation each, on whether the call started before the channel went
/// idle (and so runs on the current active state) or after (and so must exit
/// idle).  Invariant: if `calls >= 0`, `current` is `Some`.
pub(crate) struct IdleManager<T> {
    /// The active state, or `None` if the channel is idle.
    current: ArcSwapOption<T>,
    /// Held while entering or exiting idle.
    writer: Mutex<Writer>,
    /// The number of active calls, plus [`IDLE`] if the channel is idle.
    calls: AtomicI64,
    /// The time of the most recent activity (a call ending or the channel
    /// exiting idle), as nanoseconds since `epoch`.
    last_activity: AtomicU64,
    epoch: Instant,
    runtime: GrpcRuntime,
    /// Zero disables idleness.
    idle_timeout: Duration,
}

/// State only accessed while entering or exiting idle.
struct Writer {
    /// The idle timer task, set while the channel is not idle.
    timer: Option<BoxedTaskHandle>,
}

impl<T: Send + Sync + 'static> IdleManager<T> {
    /// Creates an `IdleManager` for a channel that starts idle.  If
    /// `idle_timeout` is zero, the channel never re-enters idle once it exits.
    pub(crate) fn new(runtime: GrpcRuntime, idle_timeout: Duration) -> Arc<Self> {
        Arc::new(Self {
            current: ArcSwapOption::empty(),
            writer: Mutex::new(Writer { timer: None }),
            calls: AtomicI64::new(IDLE),
            last_activity: AtomicU64::new(0),
            epoch: runtime.now(),
            runtime,
            idle_timeout,
        })
    }

    /// Returns the active state, or `None` if the channel is idle.
    pub(crate) fn load(&self) -> Option<Arc<T>> {
        self.current.load_full()
    }

    /// Registers a new call, returning the active state to start it on,
    /// creating it with `create` if the channel is idle.  The channel will not
    /// enter idle until the returned guard is dropped.
    pub(crate) fn start_call(
        self: &Arc<Self>,
        create: impl FnOnce() -> Arc<T>,
    ) -> (Arc<T>, CallGuard<T>) {
        // Create the guard first so the call is unregistered even if `create`
        // panics.
        let guard = CallGuard {
            manager: self.clone(),
        };
        // The call must be counted *before* loading `current`; see the
        // invariant on `IdleManager`.
        if self.calls.fetch_add(1, SeqCst) >= 0 {
            let current = self
                .current
                .load_full()
                .expect("active state must exist while calls >= 0");
            return (current, guard);
        }
        (self.exit_idle(create), guard)
    }

    /// Returns the active state, creating it with `create` if the channel is
    /// idle.  Unlike [`start_call`](Self::start_call), the channel may enter
    /// idle again at any time.
    pub(crate) fn get_or_create(self: &Arc<Self>, create: impl FnOnce() -> Arc<T>) -> Arc<T> {
        if let Some(current) = self.current.load_full() {
            return current;
        }
        self.exit_idle(create)
    }

    /// The slow path: creates the active state if the channel is idle.
    fn exit_idle(self: &Arc<Self>, create: impl FnOnce() -> Arc<T>) -> Arc<T> {
        let mut writer = self.writer.lock();
        if let Some(current) = self.current.load_full() {
            // Another caller exited idle while we waited for the lock.  It
            // removed the sentinel, preserving our call's increment (if any).
            return current;
        }
        let current = create();
        self.current.store(Some(current.clone()));
        self.record_activity();
        // Remove the sentinel, keeping the count of calls that arrived while
        // idle.  Atomic arithmetic wraps, so this cancels out the earlier
        // addition of IDLE.
        self.calls.fetch_sub(IDLE, SeqCst);
        if !self.idle_timeout.is_zero() {
            let timer = Self::run_idle_timer(Arc::downgrade(self), self.runtime.clone());
            // The writer lock is held, so the timer cannot enter idle (and
            // clear `writer.timer`) before its handle is stored.
            writer.timer = Some(self.runtime.spawn(Box::pin(timer)));
        }
        current
    }

    /// Waits until the channel has had no calls for `idle_timeout`, then
    /// enters idle.  Exits early if the `IdleManager` is dropped.
    async fn run_idle_timer(manager: Weak<Self>, runtime: GrpcRuntime) {
        loop {
            // Every wait is computed from the recorded activity time, so the
            // timeout is measured from when the channel exited idle even if
            // this task first runs later.
            let wait = {
                let Some(manager) = manager.upgrade() else {
                    return;
                };
                match manager.try_enter_idle() {
                    // Drops the active state from the timer task.
                    Ok(_old) => return,
                    Err(wait) => wait,
                }
            };
            runtime.sleep(wait).await;
        }
    }

    /// Enters idle if the channel has had no calls for `idle_timeout`,
    /// returning the old active state.  Otherwise returns how long to wait
    /// before trying again.
    fn try_enter_idle(&self) -> Result<Option<Arc<T>>, Duration> {
        if self.calls.load(SeqCst) > 0 {
            return Err(self.idle_timeout);
        }
        let last_activity = self.last_activity.load(SeqCst);
        let idle_at = last_activity.saturating_add(duration_nanos(self.idle_timeout));
        let now = self.now_nanos();
        if now < idle_at {
            return Err(Duration::from_nanos(idle_at - now));
        }

        let mut writer = self.writer.lock();
        if self
            .calls
            .compare_exchange(0, IDLE, SeqCst, SeqCst)
            .is_err()
        {
            return Err(self.idle_timeout);
        }
        // A call may have started and ended since the checks above.  Calls
        // record activity before they are uncounted, and any new activity is
        // timestamped at or after `now`, which is after `last_activity`, so a
        // change is always detected.
        if self.last_activity.load(SeqCst) != last_activity {
            // Undo.  Calls that observed the sentinel are waiting for the lock
            // and will find the active state still present.
            self.calls.fetch_sub(IDLE, SeqCst);
            return Err(self.idle_timeout);
        }
        // This is the running task's own handle; dropping it does not abort
        // the task.
        writer.timer = None;
        Ok(self.current.swap(None))
    }

    fn record_activity(&self) {
        self.last_activity.store(self.now_nanos(), SeqCst);
    }

    fn now_nanos(&self) -> u64 {
        duration_nanos(self.runtime.now().saturating_duration_since(self.epoch))
    }
}

impl<T> Drop for IdleManager<T> {
    fn drop(&mut self) {
        if let Some(timer) = self.writer.get_mut().timer.take() {
            timer.abort();
        }
    }
}

fn duration_nanos(d: Duration) -> u64 {
    u64::try_from(d.as_nanos()).unwrap_or(u64::MAX)
}

/// Keeps the channel from entering idle while a call is active.
pub(crate) struct CallGuard<T: Send + Sync + 'static> {
    manager: Arc<IdleManager<T>>,
}

impl<T: Send + Sync + 'static> Drop for CallGuard<T> {
    fn drop(&mut self) {
        // Record activity *before* uncounting the call; see try_enter_idle.
        self.manager.record_activity();
        self.manager.calls.fetch_sub(1, SeqCst);
    }
}

/// Wraps a call's [`RecvStream`], keeping the channel from entering idle until
/// the call completes: when the stream yields its trailers or is dropped
/// (which cancels the call).
pub(crate) struct IdleTrackingRecvStream<R, T: Send + Sync + 'static> {
    recv_stream: R,
    guard: Option<CallGuard<T>>,
}

impl<R, T: Send + Sync + 'static> IdleTrackingRecvStream<R, T> {
    pub(crate) fn new(recv_stream: R, guard: CallGuard<T>) -> Self {
        Self {
            recv_stream,
            guard: Some(guard),
        }
    }
}

impl<R: RecvStream, T: Send + Sync + 'static> RecvStream for IdleTrackingRecvStream<R, T> {
    async fn recv(&mut self, msg: &mut dyn RecvMessage) -> ResponseStreamItem {
        let item = self.recv_stream.recv(msg).await;
        match item {
            ResponseStreamItem::Trailers(_) | ResponseStreamItem::StreamClosed => {
                self.guard = None;
            }
            ResponseStreamItem::Headers(_) | ResponseStreamItem::Message => {}
        }
        item
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Barrier;
    use std::sync::atomic::AtomicUsize;

    use super::*;
    use crate::client::Trailers;
    use crate::client::test_util::NopRecvMessage;
    use crate::rt::test_runtime;

    const TIMEOUT: Duration = Duration::from_secs(30 * 60);

    /// Active state that counts how many instances are alive.
    struct State(Arc<AtomicUsize>);

    impl State {
        fn new(live: &Arc<AtomicUsize>) -> Arc<Self> {
            live.fetch_add(1, SeqCst);
            Arc::new(Self(live.clone()))
        }
    }

    impl Drop for State {
        fn drop(&mut self) {
            self.0.fetch_sub(1, SeqCst);
        }
    }

    /// Yields the given items in order, then `StreamClosed`.
    struct ItemStream(Vec<ResponseStreamItem>);

    impl RecvStream for ItemStream {
        async fn recv(&mut self, _: &mut dyn RecvMessage) -> ResponseStreamItem {
            if self.0.is_empty() {
                return ResponseStreamItem::StreamClosed;
            }
            self.0.remove(0)
        }
    }

    fn setup(timeout: Duration) -> (Arc<IdleManager<State>>, Arc<AtomicUsize>) {
        (
            IdleManager::new(test_runtime(), timeout),
            Arc::new(AtomicUsize::new(0)),
        )
    }

    /// Lets spawned tasks (the idle timer) run without advancing time.
    async fn settle() {
        for _ in 0..10 {
            tokio::task::yield_now().await;
        }
    }

    async fn advance(d: Duration) {
        tokio::time::advance(d).await;
        settle().await;
    }

    #[tokio::test(start_paused = true)]
    async fn starts_idle() {
        let (manager, live) = setup(TIMEOUT);
        assert!(manager.load().is_none());
        assert_eq!(live.load(SeqCst), 0);
    }

    #[tokio::test(start_paused = true)]
    async fn enters_idle_after_timeout_without_calls() {
        let (manager, live) = setup(TIMEOUT);
        manager.get_or_create(|| State::new(&live));
        assert_eq!(live.load(SeqCst), 1);

        advance(TIMEOUT - Duration::from_secs(1)).await;
        assert!(manager.load().is_some());

        advance(Duration::from_secs(1)).await;
        assert!(manager.load().is_none());
        assert_eq!(live.load(SeqCst), 0, "active state was not dropped");
    }

    #[tokio::test(start_paused = true)]
    async fn active_call_prevents_idle_and_timeout_restarts_when_it_ends() {
        let (manager, live) = setup(TIMEOUT);
        let (_, guard) = manager.start_call(|| State::new(&live));

        advance(TIMEOUT * 3).await;
        assert!(manager.load().is_some());

        drop(guard);
        advance(TIMEOUT - Duration::from_secs(1)).await;
        assert!(manager.load().is_some());

        advance(Duration::from_secs(1)).await;
        assert!(manager.load().is_none());
        assert_eq!(live.load(SeqCst), 0);
    }

    #[tokio::test(start_paused = true)]
    async fn call_after_idle_creates_new_state() {
        let (manager, live) = setup(TIMEOUT);
        manager.get_or_create(|| State::new(&live));
        advance(TIMEOUT).await;
        assert!(manager.load().is_none());

        let mut created = false;
        let (_, guard) = manager.start_call(|| {
            created = true;
            State::new(&live)
        });
        assert!(created);
        assert_eq!(live.load(SeqCst), 1);
        drop(guard);

        // The new state has its own idle timer.
        advance(TIMEOUT).await;
        assert!(manager.load().is_none());
        assert_eq!(live.load(SeqCst), 0);
    }

    #[tokio::test(start_paused = true)]
    async fn zero_timeout_disables_idleness() {
        let (manager, live) = setup(Duration::ZERO);
        manager.get_or_create(|| State::new(&live));
        advance(TIMEOUT * 100).await;
        assert!(manager.load().is_some());
    }

    #[tokio::test(start_paused = true)]
    async fn recv_stream_releases_guard_on_trailers() {
        let (manager, live) = setup(TIMEOUT);
        let (_, guard) = manager.start_call(|| State::new(&live));
        let mut stream = IdleTrackingRecvStream::new(
            ItemStream(vec![ResponseStreamItem::Trailers(Trailers::new(Ok(())))]),
            guard,
        );
        stream.recv(&mut NopRecvMessage).await;
        // Keep the stream alive: the trailers alone end the call.
        advance(TIMEOUT).await;
        assert!(manager.load().is_none());
        drop(stream);
    }

    #[tokio::test(start_paused = true)]
    async fn recv_stream_releases_guard_on_drop() {
        let (manager, live) = setup(TIMEOUT);
        let (_, guard) = manager.start_call(|| State::new(&live));
        let stream = IdleTrackingRecvStream::new(ItemStream(vec![]), guard);
        advance(TIMEOUT).await;
        assert!(manager.load().is_some());
        drop(stream);
        advance(TIMEOUT).await;
        assert!(manager.load().is_none());
    }

    #[tokio::test(start_paused = true)]
    async fn dropping_manager_aborts_timer() {
        let (manager, live) = setup(TIMEOUT);
        manager.get_or_create(|| State::new(&live));
        drop(manager);
        assert_eq!(live.load(SeqCst), 0);
        advance(TIMEOUT).await;
    }

    // Races calls against the idle timer: every call must run on the state
    // that stays current for the call's entire duration.
    #[test]
    fn concurrent_calls_race_with_idle() {
        const THREADS: usize = 8;
        /// Run until the channel has exited idle this many times.
        const TARGET_CREATIONS: usize = 50;
        const MAX_ITERS: usize = 10_000_000;
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .unwrap();
        let _guard = rt.enter();
        // A tiny timeout makes the timer fire constantly.
        let (manager, live) = setup(Duration::from_micros(1));
        let created = AtomicUsize::new(0);
        let barrier = Barrier::new(THREADS);
        std::thread::scope(|s| {
            for _ in 0..THREADS {
                s.spawn(|| {
                    let _rt = rt.enter();
                    barrier.wait();
                    for i in 0.. {
                        if created.load(SeqCst) >= TARGET_CREATIONS {
                            break;
                        }
                        assert!(i < MAX_ITERS, "the channel rarely entered idle");
                        if i % 64 == 0 {
                            // Leave gaps without calls (longer than the timer
                            // granularity) so the timer can enter idle.
                            std::thread::sleep(Duration::from_millis(1));
                        }
                        let (state, guard) = manager.start_call(|| {
                            created.fetch_add(1, SeqCst);
                            State::new(&live)
                        });
                        let current = manager.load().expect("idle during an active call");
                        assert!(Arc::ptr_eq(&state, &current), "call on stale state");
                        drop(current);
                        drop(state);
                        drop(guard);
                    }
                });
            }
        });
    }
}
