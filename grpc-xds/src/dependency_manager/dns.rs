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

//! LogicalDNS watches, bridged to `grpc`'s `"dns"` name resolver.

use std::collections::HashMap;
use std::collections::HashSet;
use std::collections::VecDeque;
use std::net::Ipv6Addr;
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::PoisonError;
use std::task::Context;
use std::task::Waker;

use grpc::__unstable::client::name_resolution::ChannelController;
use grpc::__unstable::client::name_resolution::Endpoint;
use grpc::__unstable::client::name_resolution::Resolver;
use grpc::__unstable::client::name_resolution::ResolverBuilder;
use grpc::__unstable::client::name_resolution::ResolverOptions;
use grpc::__unstable::client::name_resolution::ResolverUpdate;
use grpc::__unstable::client::name_resolution::Target;
use grpc::__unstable::client::name_resolution::WorkScheduler;
use grpc::__unstable::client::name_resolution::registry::global_registry;
use grpc::__unstable::client::service_config::ParseResult;
use grpc::rt::GrpcRuntime;

use super::cluster_graph::DnsTarget;
use super::state::WatchState;
use crate::resource::EndpointAddress;

/// Monotonic identifier for an active DNS resolver, used to filter stale
/// `schedule_work` callbacks from dropped resolvers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct WatchId(u64);

/// The active LogicalDNS watches and their cached states.
pub(super) struct DnsWatches {
    watches: HashMap<Arc<DnsTarget>, DnsWatch>,
    /// Maps each [`DnsWatchKind::Active`] watch's [`WatchId`] back to its
    /// `Arc<DnsTarget>` key, so [`DnsWorkScheduler`] only stores and queues
    /// `WatchId` under the lock.
    targets_by_id: HashMap<WatchId, Arc<DnsTarget>>,
    runtime: GrpcRuntime,
    authority: String,
    builder: Option<Arc<dyn ResolverBuilder>>,
    wake: Arc<Mutex<DnsWakeState>>,
    /// Reusable buffer swapped with `wake.pending_order` on each poll so
    /// steady-state wakeups do not allocate under the mutex.
    pending_ids: VecDeque<WatchId>,
    /// Set when a [`DnsWatchKind::FailedToStart`] watch has an unsurfaced
    /// construction error.
    has_pending_errors: bool,
    next_id: u64,
}

enum DnsWatchKind {
    Active {
        id: WatchId,
        resolver: Box<dyn Resolver>,
    },
    /// The watch failed to construct (e.g. missing `"dns"` builder or invalid
    /// target); `pending_error` is applied once on the next poll.
    FailedToStart { pending_error: Option<Arc<str>> },
}

struct DnsWatch {
    kind: DnsWatchKind,
    state: WatchState<[EndpointAddress]>,
}

/// Shared wakeup queue between [`DnsWatches`] and its [`DnsWorkScheduler`]s.
#[derive(Default)]
struct DnsWakeState {
    pending_order: VecDeque<WatchId>,
    pending_set: HashSet<WatchId>,
    waker: Option<Waker>,
}

struct DnsWorkScheduler {
    id: WatchId,
    wake: Arc<Mutex<DnsWakeState>>,
}

impl WorkScheduler for DnsWorkScheduler {
    fn schedule_work(&self) {
        let waker = {
            let mut state = self.wake.lock().unwrap_or_else(PoisonError::into_inner);
            if state.pending_set.insert(self.id) {
                state.pending_order.push_back(self.id);
            }
            state.waker.take()
        };
        if let Some(waker) = waker {
            waker.wake();
        }
    }
}

/// [`ChannelController`] bridged to a single LogicalDNS watch during
/// [`Resolver::work`].
struct DnsChannelController<'a> {
    target: &'a DnsTarget,
    state: &'a mut WatchState<[EndpointAddress]>,
    received_update: &'a mut bool,
}

impl ChannelController for DnsChannelController<'_> {
    fn update(&mut self, update: ResolverUpdate) -> Result<(), String> {
        *self.received_update = true;
        let describe = |detail: &str| {
            format!(
                "DNS resolution for {}: {detail}",
                format_host_port(self.target)
            )
        };
        let addresses = match update.endpoints.and_then(extract_addresses) {
            Ok(addresses) => addresses,
            Err(err) => {
                let message = describe(&err);
                self.state.on_resolution_error(message.as_str().into());
                return Err(message);
            }
        };
        let note = update.resolution_note.filter(|note| !note.is_empty());
        let note = if addresses.is_empty() {
            Some(describe(note.as_deref().unwrap_or("returned no addresses")).into())
        } else {
            note.map(Arc::from)
        };
        *self.state = WatchState::Ready {
            value: addresses.into(),
            note,
        };
        Ok(())
    }

    fn parse_service_config(&self, _config: &str) -> ParseResult {
        Err("service config parsing is not supported for LogicalDNS".to_owned())
    }
}

impl Drop for DnsWatches {
    fn drop(&mut self) {
        let waker = self
            .wake
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .waker
            .take();
        drop(waker);
    }
}

impl DnsWatches {
    pub(super) fn new(runtime: GrpcRuntime, authority: String) -> Self {
        Self::build(runtime, authority, global_registry().get("dns"))
    }

    fn build(
        runtime: GrpcRuntime,
        authority: String,
        builder: Option<Arc<dyn ResolverBuilder>>,
    ) -> Self {
        Self {
            watches: HashMap::new(),
            targets_by_id: HashMap::new(),
            runtime,
            authority,
            builder,
            wake: Arc::new(Mutex::new(DnsWakeState::default())),
            pending_ids: VecDeque::new(),
            has_pending_errors: false,
            next_id: 0,
        }
    }

    pub(super) fn get(&self, target: &DnsTarget) -> Option<&WatchState<[EndpointAddress]>> {
        self.watches.get(target).map(|watch| &watch.state)
    }

    /// Makes the watched LogicalDNS set match `required`, starting new
    /// resolvers and dropping unneeded ones.
    pub(super) fn reconcile(&mut self, required: &HashSet<DnsTarget>) {
        let mut removed_ids = Vec::new();
        self.watches.retain(|target, watch| {
            let keep = required.contains(target.as_ref());
            if !keep && let DnsWatchKind::Active { id, .. } = watch.kind {
                self.targets_by_id.remove(&id);
                removed_ids.push(id);
            }
            keep
        });
        if self.watches.is_empty() {
            self.has_pending_errors = false;
        }

        for target in required {
            if !self.watches.contains_key(target) {
                self.start_watch(Arc::new(target.clone()));
            }
        }

        if !removed_ids.is_empty() {
            let old_waker = {
                let mut wake = self.wake.lock().unwrap_or_else(PoisonError::into_inner);
                let DnsWakeState {
                    pending_order,
                    pending_set,
                    waker,
                } = &mut *wake;
                for id in &removed_ids {
                    pending_set.remove(id);
                }
                pending_order.retain(|id| pending_set.contains(id));
                if self.targets_by_id.is_empty() {
                    waker.take()
                } else {
                    None
                }
            };
            drop(old_waker);
        }
    }

    fn start_watch(&mut self, target: Arc<DnsTarget>) {
        let Some(builder) = &self.builder else {
            let reason: Arc<str> = format!(
                "DNS resolution for {}: no dns resolver registered",
                format_host_port(&target)
            )
            .into();
            self.insert_failed_watch(target, reason);
            return;
        };

        let parsed = match build_dns_target(&target) {
            Ok(parsed) => parsed,
            Err(err) => {
                let reason: Arc<str> = format!(
                    "DNS resolution for {}: invalid target: {err}",
                    format_host_port(&target)
                )
                .into();
                self.insert_failed_watch(target, reason);
                return;
            }
        };

        let id = WatchId(self.next_id);
        self.next_id = self.next_id.wrapping_add(1);

        let work_scheduler: Arc<dyn WorkScheduler> = Arc::new(DnsWorkScheduler {
            id,
            wake: Arc::clone(&self.wake),
        });
        let options =
            ResolverOptions::new(self.authority.clone(), self.runtime.clone(), work_scheduler);
        let resolver = builder.build(&parsed, options);
        self.targets_by_id.insert(id, Arc::clone(&target));
        self.watches.insert(
            target,
            DnsWatch {
                kind: DnsWatchKind::Active { id, resolver },
                state: WatchState::Pending,
            },
        );
    }

    fn insert_failed_watch(&mut self, target: Arc<DnsTarget>, reason: Arc<str>) {
        self.has_pending_errors = true;
        self.watches.insert(
            target,
            DnsWatch {
                kind: DnsWatchKind::FailedToStart {
                    pending_error: Some(reason),
                },
                state: WatchState::Pending,
            },
        );
    }

    /// Triggers re-resolution on every active LogicalDNS watch (gRFC A74).
    pub(super) fn resolve_all(&mut self) {
        for watch in self.watches.values_mut() {
            if let DnsWatchKind::Active { resolver, .. } = &mut watch.kind {
                resolver.resolve_now();
            }
        }
    }

    /// Applies one pass of ready DNS work to the watches. Returns true only
    /// if a resolver delivered an update or a startup error was applied.
    ///
    /// Work scheduled synchronously while a resolver's `work()` runs is left
    /// for the next poll so a batch remains bounded.
    pub(super) fn poll_updates(&mut self, cx: &mut Context<'_>) -> bool {
        let mut received_update = false;
        if std::mem::take(&mut self.has_pending_errors) {
            for watch in self.watches.values_mut() {
                if let DnsWatchKind::FailedToStart { pending_error } = &mut watch.kind
                    && let Some(reason) = pending_error.take()
                {
                    watch.state.on_resolution_error(reason);
                    received_update = true;
                }
            }
        }
        if self.targets_by_id.is_empty() {
            return received_update;
        }

        let old_waker = {
            let mut wake = self.wake.lock().unwrap_or_else(PoisonError::into_inner);
            let old_waker = if wake
                .waker
                .as_ref()
                .is_none_or(|waker| !waker.will_wake(cx.waker()))
            {
                wake.waker.replace(cx.waker().clone())
            } else {
                None
            };
            wake.pending_set.clear();
            std::mem::swap(&mut wake.pending_order, &mut self.pending_ids);
            old_waker
        };
        drop(old_waker);

        while let Some(id) = self.pending_ids.pop_front() {
            let Some(target) = self.targets_by_id.get(&id) else {
                continue;
            };
            let watch = self
                .watches
                .get_mut(target)
                .expect("targets_by_id only contains keys present in watches");
            let DnsWatchKind::Active { resolver, .. } = &mut watch.kind else {
                unreachable!("targets_by_id only contains Active watches");
            };
            resolver.work(&mut DnsChannelController {
                target,
                state: &mut watch.state,
                received_update: &mut received_update,
            });
        }
        received_update
    }
}

fn format_host_port(target: &DnsTarget) -> String {
    if target.host.parse::<Ipv6Addr>().is_ok() {
        format!("[{}]:{}", target.host, target.port)
    } else {
        format!("{}:{}", target.host, target.port)
    }
}

fn build_dns_target(target: &DnsTarget) -> Result<Target, String> {
    if target.host.is_empty() {
        return Err("host is empty".to_owned());
    }
    if target.host.chars().any(|c| {
        c.is_ascii_control() || c.is_whitespace() || matches!(c, '/' | '\\' | '?' | '#' | '@' | '%')
    }) {
        return Err(format!(
            "host {:?} contains invalid characters",
            target.host
        ));
    }
    let uri = format!("dns:///{}", format_host_port(target));
    uri.parse::<Target>()
        .map_err(|err| format!("failed to parse DNS target {uri:?}: {err}"))
}

fn extract_addresses(endpoints: Vec<Endpoint>) -> Result<Vec<EndpointAddress>, String> {
    let mut addresses = Vec::new();
    for address in endpoints.into_iter().flat_map(|ep| ep.addresses) {
        let raw = &*address.address;
        let sock: SocketAddr = raw
            .parse()
            .map_err(|err| format!("invalid endpoint address {raw:?}: {err}"))?;
        addresses.push(EndpointAddress {
            host: sock.ip().to_string(),
            port: sock.port(),
        });
    }
    Ok(addresses)
}

#[cfg(test)]
impl DnsWatches {
    pub(super) fn with_fake(
        runtime: GrpcRuntime,
        authority: String,
        dns: Option<Arc<test_dns::FakeDns>>,
    ) -> Self {
        Self::build(
            runtime,
            authority,
            dns.map(|dns| dns as Arc<dyn ResolverBuilder>),
        )
    }

    pub(super) fn targets(&self) -> impl Iterator<Item = &DnsTarget> {
        self.watches.keys().map(Arc::as_ref)
    }
}

#[cfg(test)]
pub(super) mod test_dns {
    use std::collections::HashMap;
    use std::collections::VecDeque;
    use std::sync::Arc;
    use std::sync::Mutex;
    use std::sync::PoisonError;

    use grpc::__unstable::client::name_resolution::ChannelController;
    use grpc::__unstable::client::name_resolution::Endpoint;
    use grpc::__unstable::client::name_resolution::Resolver;
    use grpc::__unstable::client::name_resolution::ResolverBuilder;
    use grpc::__unstable::client::name_resolution::ResolverOptions;
    use grpc::__unstable::client::name_resolution::ResolverUpdate;
    use grpc::__unstable::client::name_resolution::TCP_IP_NETWORK_TYPE;
    use grpc::__unstable::client::name_resolution::Target;
    use grpc::__unstable::client::name_resolution::WorkScheduler;
    use grpc::core::Address;

    struct Instance {
        host_port: String,
        scheduler: Arc<dyn WorkScheduler>,
        queued: VecDeque<(ResolverUpdate, bool)>,
        resolve_now_calls: usize,
        work_calls: usize,
        dropped: bool,
    }

    #[derive(Default)]
    struct FakeDnsState {
        instances: Vec<Instance>,
        on_build: HashMap<String, VecDeque<ResolverUpdate>>,
    }

    /// Controllable in-memory DNS [`ResolverBuilder`] for unit tests.
    #[derive(Default)]
    pub(in crate::dependency_manager) struct FakeDns {
        state: Arc<Mutex<FakeDnsState>>,
    }

    struct FakeDnsResolver {
        id: usize,
        state: Arc<Mutex<FakeDnsState>>,
    }

    impl FakeDns {
        pub(in crate::dependency_manager) fn new() -> Arc<Self> {
            Arc::new(Self::default())
        }

        /// Schedules `update` synchronously inside [`ResolverBuilder::build`]
        /// the next time a resolver is built for `host_port`.
        pub(in crate::dependency_manager) fn schedule_on_build(
            &self,
            host_port: &str,
            update: ResolverUpdate,
        ) {
            let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            state
                .on_build
                .entry(host_port.to_owned())
                .or_default()
                .push_back(update);
        }

        /// Queues `update` on the most recently built resolver for `host_port`
        /// and calls its [`WorkScheduler::schedule_work`].
        pub(in crate::dependency_manager) fn emit(&self, host_port: &str, update: ResolverUpdate) {
            self.emit_with_reschedule(host_port, update, false);
        }

        /// Queues `update` and, when `reschedule_in_work` is `true`, causes
        /// [`Resolver::work`] to synchronously call `schedule_work()` after
        /// delivering `update` (leaving subsequent queued items for the next
        /// `work()` call).
        pub(in crate::dependency_manager) fn emit_with_reschedule(
            &self,
            host_port: &str,
            update: ResolverUpdate,
            reschedule_in_work: bool,
        ) {
            let scheduler = {
                let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
                let instance = state
                    .instances
                    .iter_mut()
                    .rev()
                    .find(|instance| instance.host_port == host_port)
                    .unwrap_or_else(|| panic!("no DNS resolver built for {host_port}"));
                instance.queued.push_back((update, reschedule_in_work));
                Arc::clone(&instance.scheduler)
            };
            scheduler.schedule_work();
        }

        /// Schedules work on a specific built resolver instance by 0-based
        /// creation index (useful for exercising stale wakeups from dropped
        /// resolvers).
        pub(in crate::dependency_manager) fn schedule_instance(&self, id: usize) {
            let scheduler = {
                let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
                Arc::clone(&state.instances[id].scheduler)
            };
            scheduler.schedule_work();
        }

        pub(in crate::dependency_manager) fn resolve_now_count(&self, host_port: &str) -> usize {
            let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            state
                .instances
                .iter()
                .filter(|instance| instance.host_port == host_port)
                .map(|instance| instance.resolve_now_calls)
                .sum()
        }

        pub(in crate::dependency_manager) fn work_calls(&self, id: usize) -> usize {
            let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            state.instances[id].work_calls
        }

        pub(in crate::dependency_manager) fn is_dropped(&self, host_port: &str) -> bool {
            let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            state
                .instances
                .iter()
                .rev()
                .find(|instance| instance.host_port == host_port)
                .map(|instance| instance.dropped)
                .unwrap_or_else(|| panic!("no DNS resolver built for {host_port}"))
        }

        pub(in crate::dependency_manager) fn update_with_addrs(
            addrs: &[&str],
            note: Option<&str>,
        ) -> ResolverUpdate {
            let endpoints = addrs
                .iter()
                .map(|addr| {
                    let mut address = Address::default();
                    address.network_type = TCP_IP_NETWORK_TYPE;
                    address.address = (*addr).to_owned().into();
                    let mut endpoint = Endpoint::default();
                    endpoint.addresses = vec![address];
                    endpoint
                })
                .collect();
            let mut update = ResolverUpdate::default();
            update.endpoints = Ok(endpoints);
            update.resolution_note = note.map(str::to_owned);
            update
        }

        pub(in crate::dependency_manager) fn update_with_error(err: &str) -> ResolverUpdate {
            let mut update = ResolverUpdate::default();
            update.endpoints = Err(err.to_owned());
            update
        }
    }

    impl ResolverBuilder for FakeDns {
        fn build(&self, target: &Target, options: ResolverOptions) -> Box<dyn Resolver> {
            let host_port = target
                .path()
                .strip_prefix('/')
                .unwrap_or(target.path())
                .to_owned();
            let scheduler = Arc::clone(&options.work_scheduler);
            let (id, should_schedule) = {
                let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
                let mut queued = VecDeque::new();
                if let Some(update) = state
                    .on_build
                    .get_mut(&host_port)
                    .and_then(VecDeque::pop_front)
                {
                    queued.push_back((update, false));
                }
                let should_schedule = !queued.is_empty();
                let id = state.instances.len();
                state.instances.push(Instance {
                    host_port,
                    scheduler: Arc::clone(&scheduler),
                    queued,
                    resolve_now_calls: 0,
                    work_calls: 0,
                    dropped: false,
                });
                (id, should_schedule)
            };
            if should_schedule {
                scheduler.schedule_work();
            }
            Box::new(FakeDnsResolver {
                id,
                state: Arc::clone(&self.state),
            })
        }

        fn scheme(&self) -> &str {
            "dns"
        }

        fn is_valid_uri(&self, _uri: &Target) -> bool {
            true
        }
    }

    impl Resolver for FakeDnsResolver {
        fn resolve_now(&mut self) {
            let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            state.instances[self.id].resolve_now_calls += 1;
        }

        fn work(&mut self, channel_controller: &mut dyn ChannelController) {
            let (updates, reschedule_scheduler) = {
                let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
                let instance = &mut state.instances[self.id];
                instance.work_calls += 1;
                let mut updates = Vec::new();
                let mut reschedule = false;
                while let Some((update, reschedule_after)) = instance.queued.pop_front() {
                    updates.push(update);
                    if reschedule_after {
                        reschedule = true;
                        break;
                    }
                }
                let scheduler = reschedule.then(|| Arc::clone(&instance.scheduler));
                (updates, scheduler)
            };
            for update in updates {
                let _ = channel_controller.update(update);
            }
            if let Some(scheduler) = reschedule_scheduler {
                scheduler.schedule_work();
            }
        }
    }

    impl Drop for FakeDnsResolver {
        fn drop(&mut self) {
            let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            state.instances[self.id].dropped = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicUsize;
    use std::sync::atomic::Ordering;
    use std::task::Wake;
    use std::task::Waker;

    use grpc::rt::test_runtime;

    use super::test_dns::FakeDns;
    use super::*;

    fn dns_target(host: &str) -> DnsTarget {
        DnsTarget {
            host: host.to_owned(),
            port: 443,
        }
    }

    fn test_dns_watches(dns: Option<Arc<FakeDns>>) -> DnsWatches {
        DnsWatches::with_fake(test_runtime(), "example.com:443".to_owned(), dns)
    }

    #[derive(Default)]
    struct CountingWaker(AtomicUsize);

    impl Wake for CountingWaker {
        fn wake(self: Arc<Self>) {
            self.0.fetch_add(1, Ordering::Relaxed);
        }
    }

    #[test]
    fn dns_target_brackets_ipv6_literals() {
        let target = build_dns_target(&dns_target("::1")).unwrap();
        assert_eq!(target.path(), "/[::1]:443");
    }

    #[test]
    fn controller_requests_retries_only_for_errors() {
        let mut controller = DnsChannelController {
            target: &dns_target("example.com"),
            state: &mut WatchState::Pending,
            received_update: &mut false,
        };
        controller
            .update(FakeDns::update_with_addrs(&["10.0.0.1:443"], None))
            .unwrap();

        let err = controller
            .update(FakeDns::update_with_error("SERVFAIL"))
            .unwrap_err();
        assert!(err.contains("SERVFAIL"));
        let err = controller
            .update(FakeDns::update_with_addrs(&["not-a-sockaddr"], None))
            .unwrap_err();
        assert!(err.contains("invalid endpoint address"));

        for (note, expected) in [
            (Some("no records"), "no records"),
            (None, "returned no addresses"),
        ] {
            controller
                .update(FakeDns::update_with_addrs(&[], note))
                .unwrap();
            assert!(matches!(
                controller.state,
                WatchState::Ready { value, note: Some(note) }
                    if value.is_empty() && note.contains(expected)
            ));
        }
    }

    #[test]
    fn reports_missing_builder_and_invalid_target_as_error() {
        let target = dns_target("example.com");
        let mut watches = test_dns_watches(None);
        watches.reconcile(&HashSet::from([target.clone()]));
        let mut cx = Context::from_waker(Waker::noop());
        assert!(watches.poll_updates(&mut cx));
        assert!(matches!(
            watches.get(&target),
            Some(WatchState::Failed(reason)) if reason.contains("no dns resolver registered")
        ));
        assert!(!watches.poll_updates(&mut cx));

        let bad_target = dns_target("bad/host");
        let mut watches = test_dns_watches(Some(FakeDns::new()));
        watches.reconcile(&HashSet::from([bad_target.clone()]));
        assert!(watches.poll_updates(&mut cx));
        assert!(matches!(
            watches.get(&bad_target),
            Some(WatchState::Failed(reason)) if reason.contains("invalid target")
        ));
    }

    #[test]
    fn stale_wakeup_from_dropped_watch_is_ignored() {
        let dns = FakeDns::new();
        let required = HashSet::from([dns_target("example.com")]);
        let mut watches = test_dns_watches(Some(Arc::clone(&dns)));
        let mut cx = Context::from_waker(Waker::noop());

        // Start instance 0, drop it, then re-add the same target as instance 1.
        watches.reconcile(&required);
        watches.reconcile(&HashSet::new());
        watches.reconcile(&required);

        // A late schedule_work() from dropped instance 0 must not invoke work()
        // on replacement instance 1.
        dns.schedule_instance(0);
        assert!(!watches.poll_updates(&mut cx));
        assert_eq!(dns.work_calls(0), 0);
        assert_eq!(dns.work_calls(1), 0);

        // The replacement can run work() without delivering an update.
        dns.schedule_instance(1);
        assert!(!watches.poll_updates(&mut cx));
        assert_eq!(dns.work_calls(1), 1);
    }

    #[test]
    fn self_rescheduling_resolver_is_bounded_to_one_pass_and_wakes() {
        let dns = FakeDns::new();
        let target = dns_target("example.com");
        let mut watches = test_dns_watches(Some(Arc::clone(&dns)));
        watches.reconcile(&HashSet::from([target.clone()]));

        // First update reschedules work synchronously inside work(); second
        // update must wait for the next poll while waking the current waker.
        dns.emit_with_reschedule(
            "example.com:443",
            FakeDns::update_with_addrs(&["10.0.0.1:443"], None),
            true,
        );
        dns.emit(
            "example.com:443",
            FakeDns::update_with_addrs(&["10.0.0.2:443"], None),
        );

        let wakes = Arc::new(CountingWaker::default());
        let waker = Waker::from(Arc::clone(&wakes));
        let mut cx = Context::from_waker(&waker);

        assert!(watches.poll_updates(&mut cx));
        assert_eq!(dns.work_calls(0), 1);
        assert_eq!(wakes.0.load(Ordering::Relaxed), 1);
        assert_eq!(
            watches.get(&target),
            Some(&WatchState::Ready {
                value: Arc::from([EndpointAddress {
                    host: "10.0.0.1".to_owned(),
                    port: 443,
                }]),
                note: None,
            })
        );

        assert!(watches.poll_updates(&mut cx));
        assert_eq!(dns.work_calls(0), 2);
        assert_eq!(
            watches.get(&target),
            Some(&WatchState::Ready {
                value: Arc::from([EndpointAddress {
                    host: "10.0.0.2".to_owned(),
                    port: 443,
                }]),
                note: None,
            })
        );
    }

    #[test]
    fn waker_is_registered_only_while_resolvers_are_active() {
        let mut watches = test_dns_watches(Some(FakeDns::new()));
        let mut cx = Context::from_waker(Waker::noop());

        assert!(!watches.poll_updates(&mut cx));
        assert!(watches.wake.lock().unwrap().waker.is_none());

        let target = dns_target("example.com");
        watches.reconcile(&HashSet::from([target.clone()]));
        assert_eq!(watches.get(&target), Some(&WatchState::Pending));
        assert!(!watches.poll_updates(&mut cx));
        assert!(watches.wake.lock().unwrap().waker.is_some());

        watches.reconcile(&HashSet::new());
        assert!(watches.watches.is_empty());
        assert!(watches.targets_by_id.is_empty());
        assert!(watches.wake.lock().unwrap().waker.is_none());
    }
}
