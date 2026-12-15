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
use std::sync::atomic::AtomicI32;
use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering::SeqCst;
use std::time::Duration;
use std::time::Instant;

use arc_swap::ArcSwapOption;
use parking_lot::Mutex;

use crate::rt::BoxedTaskHandle;
use crate::rt::GrpcRuntime;

/// Added to [`IdleManager::calls`] while the channel is idle.  Any call that
/// increments the counter and observes a negative value knows the channel is
/// idle (or entering idle) and must take the slow path to exit idle.
const IDLE: i32 = i32::MIN;

/// Builds the active state managed by an [`IdleManager`].
pub(crate) trait ActiveStateBuilder: Send + Sync + 'static {
    /// The active state produced by this builder.
    type Output: Send + Sync + 'static;

    /// Creates a new active state instance when exiting idle.
    fn build(&self) -> Self::Output;
}

/// Owns the active state (`B::Output`) of a channel, creating it on demand via
/// `B` and dropping it after the channel has had no calls for `idle_timeout`.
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
pub(crate) struct IdleManager<B: ActiveStateBuilder> {
    /// The active state, or `None` if the channel is idle.
    current: ArcSwapOption<B::Output>,
    /// Creates new active state instances when exiting idle.
    builder: B,
    /// Held while entering or exiting idle.
    writer: Mutex<Writer>,
    /// The number of active calls, plus [`IDLE`] if the channel is idle.
    calls: AtomicI32,
    /// The time of the most recent activity (a call or `get_or_create`
    /// ending), as nanoseconds since `epoch`.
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

impl<B: ActiveStateBuilder> IdleManager<B> {
    /// Creates an `IdleManager` for a channel that starts idle.  If
    /// `idle_timeout` is zero, the channel never re-enters idle once it exits.
    pub(crate) fn new(builder: B, runtime: GrpcRuntime, idle_timeout: Duration) -> Arc<Self> {
        Arc::new(Self {
            current: ArcSwapOption::empty(),
            builder,
            writer: Mutex::new(Writer { timer: None }),
            calls: AtomicI32::new(IDLE),
            last_activity: AtomicU64::new(0),
            epoch: runtime.now(),
            runtime,
            idle_timeout,
        })
    }

    /// Returns the active state, or `None` if the channel is idle.
    pub(crate) fn load(&self) -> Option<Arc<B::Output>> {
        self.current.load_full()
    }

    /// Registers a new call, returning the active state to start it on,
    /// creating it if the channel is idle.  The channel will not enter idle
    /// until the returned guard is dropped.
    pub(crate) fn start_call(self: &Arc<Self>) -> (Arc<B::Output>, CallGuard<B>) {
        // Create the guard first so the call is unregistered even if `build`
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
        (self.exit_idle(), guard)
    }

    /// Returns the active state, creating it if the channel is idle, and resets
    /// the idle timer by recording activity.  Unlike
    /// [`start_call`](Self::start_call), the channel may enter idle again once
    /// `idle_timeout` elapses after this call returns.
    pub(crate) fn get_or_create(self: &Arc<Self>) -> Arc<B::Output> {
        // Treat this as a zero-duration call: `start_call` ensures the active
        // state exists and prevents a concurrent idle transition, and dropping
        // the guard records activity before uncounting the call.
        let (current, _guard) = self.start_call();
        current
    }

    /// The slow path for [`start_call`](Self::start_call): creates the active
    /// state if the channel is idle.  Callers must hold a [`CallGuard`], which
    /// records activity before `calls` can drop to 0.
    fn exit_idle(self: &Arc<Self>) -> Arc<B::Output> {
        let mut writer = self.writer.lock();
        if let Some(current) = self.current.load_full() {
            // Another caller exited idle while we waited for the lock.  It
            // removed the sentinel, preserving our call's increment.
            return current;
        }
        let current = Arc::new(self.builder.build());
        self.current.store(Some(current.clone()));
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
                    Ok(()) => return,
                    Err(wait) => wait,
                }
            };
            runtime.sleep(wait).await;
        }
    }

    /// Enters idle if the channel has had no calls for `idle_timeout`.
    /// Otherwise returns how long to wait before trying again.
    fn try_enter_idle(&self) -> Result<(), Duration> {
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
            // A call started since the check above, so it will record activity
            // when it ends (at or after `now`); the channel cannot become idle
            // for at least another `idle_timeout`.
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
        let old = self.current.swap(None);
        drop(writer);
        // Drop the old state while not holding writer lock
        drop(old);
        Ok(())
    }

    fn record_activity(&self) {
        self.last_activity.store(self.now_nanos(), SeqCst);
    }

    fn now_nanos(&self) -> u64 {
        duration_nanos(self.runtime.now().saturating_duration_since(self.epoch))
    }
}

impl<B: ActiveStateBuilder> Drop for IdleManager<B> {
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
pub(crate) struct CallGuard<B: ActiveStateBuilder> {
    manager: Arc<IdleManager<B>>,
}

impl<B: ActiveStateBuilder> Drop for CallGuard<B> {
    fn drop(&mut self) {
        // Record activity *before* uncounting the call; see try_enter_idle.
        self.manager.record_activity();
        self.manager.calls.fetch_sub(1, SeqCst);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Barrier;
    use std::sync::atomic::AtomicUsize;

    use super::*;
    use crate::rt::test_runtime;

    const TIMEOUT: Duration = Duration::from_secs(30 * 60);

    /// Active state that counts how many instances are alive.
    struct State(Arc<AtomicUsize>);

    impl Drop for State {
        fn drop(&mut self) {
            self.0.fetch_sub(1, SeqCst);
        }
    }

    struct StateBuilder {
        live: Arc<AtomicUsize>,
        created: Arc<AtomicUsize>,
    }

    impl ActiveStateBuilder for StateBuilder {
        type Output = State;

        fn build(&self) -> State {
            self.created.fetch_add(1, SeqCst);
            self.live.fetch_add(1, SeqCst);
            State(self.live.clone())
        }
    }

    fn setup(
        timeout: Duration,
    ) -> (
        Arc<IdleManager<StateBuilder>>,
        Arc<AtomicUsize>,
        Arc<AtomicUsize>,
    ) {
        let live = Arc::new(AtomicUsize::new(0));
        let created = Arc::new(AtomicUsize::new(0));
        let builder = StateBuilder {
            live: live.clone(),
            created: created.clone(),
        };
        (
            IdleManager::new(builder, test_runtime(), timeout),
            live,
            created,
        )
    }

    /// Advances paused time past `d` using `sleep` (relying on Tokio's
    /// auto-advance) rather than `tokio::time::advance`, which does not wait
    /// for tasks waiting on earlier sleeps to complete:
    /// <https://docs.rs/tokio/latest/tokio/time/fn.advance.html>.
    ///
    /// Sleeps 1ms past `d` (Tokio's timer-wheel granularity) so timers with
    /// deadline `now + d` wake and run to completion in an earlier tick before
    /// this returns.
    async fn advance(d: Duration) {
        test_runtime().sleep(d + Duration::from_millis(1)).await;
    }

    #[test]
    fn starts_idle() {
        let (manager, live, _) = setup(TIMEOUT);
        assert!(manager.load().is_none());
        assert_eq!(live.load(SeqCst), 0);
    }

    #[tokio::test(start_paused = true)]
    async fn enters_idle_after_timeout_without_calls() {
        let (manager, live, _) = setup(TIMEOUT);
        manager.get_or_create();
        assert_eq!(live.load(SeqCst), 1);

        advance(TIMEOUT - Duration::from_secs(1)).await;
        assert!(manager.load().is_some());

        advance(Duration::from_secs(1)).await;
        assert!(manager.load().is_none());
        assert_eq!(live.load(SeqCst), 0, "active state was not dropped");
    }

    #[tokio::test(start_paused = true)]
    async fn get_or_create_resets_idle_timeout() {
        let (manager, live, _) = setup(TIMEOUT);
        let first = manager.get_or_create();

        advance(TIMEOUT - Duration::from_secs(1)).await;
        let second = manager.get_or_create();
        assert!(Arc::ptr_eq(&first, &second));

        // The original deadline passes without entering idle.
        advance(TIMEOUT - Duration::from_secs(1)).await;
        assert!(manager.load().is_some());

        // Enters idle once TIMEOUT elapses after the second get_or_create.
        advance(Duration::from_secs(1)).await;
        assert!(manager.load().is_none());
        drop((first, second));
        assert_eq!(live.load(SeqCst), 0);
    }

    #[tokio::test(start_paused = true)]
    async fn active_call_prevents_idle_and_timeout_restarts_when_it_ends() {
        let (manager, live, _) = setup(TIMEOUT);
        let (_, guard) = manager.start_call();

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
        let (manager, live, created) = setup(TIMEOUT);
        manager.get_or_create();
        assert_eq!(created.load(SeqCst), 1);
        advance(TIMEOUT).await;
        assert!(manager.load().is_none());

        let (_, guard) = manager.start_call();
        assert_eq!(created.load(SeqCst), 2);
        assert_eq!(live.load(SeqCst), 1);
        drop(guard);

        // The new state has its own idle timer.
        advance(TIMEOUT).await;
        assert!(manager.load().is_none());
        assert_eq!(live.load(SeqCst), 0);
    }

    #[tokio::test(start_paused = true)]
    async fn zero_timeout_disables_idleness() {
        let (manager, _, _) = setup(Duration::ZERO);
        manager.get_or_create();
        advance(TIMEOUT * 100).await;
        assert!(manager.load().is_some());
    }

    #[tokio::test(start_paused = true)]
    async fn dropping_manager_aborts_timer() {
        let (manager, live, _) = setup(TIMEOUT);
        manager.get_or_create();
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
        let (manager, _, created) = setup(Duration::from_micros(1));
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
                        let (state, guard) = manager.start_call();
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
