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
use std::net::Ipv6Addr;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::PoisonError;
use std::sync::Weak;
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
use grpc::__unstable::client::service_config::ParseResult;
use grpc::core::TcpAddress;
use grpc::rt::GrpcRuntime;

use super::cluster_graph::DnsTarget;
use super::state::WatchState;
use crate::resolver::NopResolver;
use crate::resource::EndpointAddress;

/// The active LogicalDNS watches and their cached states.
pub(super) struct DnsWatches {
    watches: HashMap<DnsTarget, DnsWatch>,
    runtime: GrpcRuntime,
    authority: String,
    builder: Option<Arc<dyn ResolverBuilder>>,
    resolution_requested: Signal,
}

struct DnsWatch {
    work: Signal,
    resolver: Box<dyn Resolver>,
    state: WatchState<[EndpointAddress]>,
}

/// Coalesces notifications until the actor polls. Each resolver has its own
/// signal, so a late callback cannot schedule work on a replacement watch.
#[derive(Default)]
struct Signal(Arc<Mutex<SignalState>>);

#[derive(Default)]
struct SignalState {
    pending: bool,
    waker: Option<Waker>,
}

impl Signal {
    fn notifier(&self) -> Notifier {
        Notifier(Arc::downgrade(&self.0))
    }

    /// Re-arm even when work is ready: `work()` can schedule itself again.
    fn poll_notified(&mut self, cx: &mut Context<'_>) -> bool {
        let mut state = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let old_waker = match &state.waker {
            Some(waker) if waker.will_wake(cx.waker()) => None,
            _ => state.waker.replace(cx.waker().clone()),
        };
        let pending = std::mem::take(&mut state.pending);
        drop(state);
        drop(old_waker);
        pending
    }
}

/// A callback must not keep a dropped watch or its task's waker alive.
#[derive(Default)]
pub(super) struct Notifier(Weak<Mutex<SignalState>>);

impl Notifier {
    pub(super) fn notify(&self) {
        let Some(state) = self.0.upgrade() else {
            return;
        };
        let waker = {
            let mut state = state.lock().unwrap_or_else(PoisonError::into_inner);
            state.pending = true;
            state.waker.take()
        };
        if let Some(waker) = waker {
            waker.wake();
        }
    }
}

impl WorkScheduler for Notifier {
    fn schedule_work(&self) {
        self.notify();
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

impl DnsWatches {
    pub(super) fn new(
        runtime: GrpcRuntime,
        authority: String,
        builder: Option<Arc<dyn ResolverBuilder>>,
    ) -> Self {
        Self {
            watches: HashMap::new(),
            runtime,
            authority,
            builder,
            resolution_requested: Signal::default(),
        }
    }

    pub(super) fn resolution_requester(&self) -> Notifier {
        self.resolution_requested.notifier()
    }

    pub(super) fn get(&self, target: &DnsTarget) -> Option<&WatchState<[EndpointAddress]>> {
        self.watches.get(target).map(|watch| &watch.state)
    }

    /// Makes the watched LogicalDNS set match `required`, starting new
    /// resolvers and dropping unneeded ones.
    pub(super) fn reconcile(&mut self, required: &HashSet<DnsTarget>) {
        self.watches.retain(|target, _| required.contains(target));
        for target in required {
            if !self.watches.contains_key(target) {
                let watch = self.start_watch(target);
                self.watches.insert(target.clone(), watch);
            }
        }
    }

    fn start_watch(&self, target: &DnsTarget) -> DnsWatch {
        let work = Signal::default();
        let options = ResolverOptions::new(
            self.authority.clone(),
            self.runtime.clone(),
            Arc::new(work.notifier()),
        );
        let resolver = match (&self.builder, build_dns_target(target)) {
            (Some(builder), Ok(target)) => builder.build(&target, options),
            (None, _) => {
                NopResolver::new_with_err("no dns resolver registered".to_owned(), options)
            }
            (_, Err(err)) => NopResolver::new_with_err(format!("invalid target: {err}"), options),
        };
        DnsWatch {
            work,
            resolver,
            state: WatchState::Pending,
        }
    }

    /// Forward re-resolution requests to all active targets, then run each
    /// ready resolver at most once. A request alone is not an update.
    pub(super) fn poll_updates(&mut self, cx: &mut Context<'_>) -> bool {
        let requested = self.resolution_requested.poll_notified(cx);
        let mut received_update = false;
        for (target, watch) in &mut self.watches {
            if requested {
                watch.resolver.resolve_now();
            }
            if watch.work.poll_notified(cx) {
                watch.resolver.work(&mut DnsChannelController {
                    target,
                    state: &mut watch.state,
                    received_update: &mut received_update,
                });
            }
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
        let Some(tcp) = address.address.downcast_ref::<TcpAddress>() else {
            return Err(format!("expected a TCP endpoint address, got {address}"));
        };
        let sock = tcp.socket_addr();
        addresses.push(EndpointAddress {
            host: sock.ip().to_string(),
            port: sock.port(),
        });
    }
    Ok(addresses)
}

#[cfg(test)]
impl DnsWatches {
    pub(super) fn targets(&self) -> impl Iterator<Item = &DnsTarget> {
        self.watches.keys()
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
    use grpc::__unstable::client::name_resolution::EndpointAddress;
    use grpc::__unstable::client::name_resolution::Resolver;
    use grpc::__unstable::client::name_resolution::ResolverBuilder;
    use grpc::__unstable::client::name_resolution::ResolverOptions;
    use grpc::__unstable::client::name_resolution::ResolverUpdate;
    use grpc::__unstable::client::name_resolution::Target;
    use grpc::__unstable::client::name_resolution::WorkScheduler;
    use grpc::core::TcpAddress;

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
    pub(crate) struct FakeDns {
        state: Arc<Mutex<FakeDnsState>>,
    }

    struct FakeDnsResolver {
        id: usize,
        state: Arc<Mutex<FakeDnsState>>,
    }

    impl FakeDns {
        pub(crate) fn new() -> Arc<Self> {
            Arc::new(Self::default())
        }

        /// Schedules `update` synchronously inside [`ResolverBuilder::build`]
        /// the next time a resolver is built for `host_port`.
        pub(crate) fn schedule_on_build(&self, host_port: &str, update: ResolverUpdate) {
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

        pub(crate) fn resolve_now_count(&self, host_port: &str) -> usize {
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

        pub(crate) fn update_with_addrs(addrs: &[&str], note: Option<&str>) -> ResolverUpdate {
            let endpoints = addrs
                .iter()
                .map(|addr| {
                    let mut endpoint = Endpoint::default();
                    endpoint.addresses =
                        vec![EndpointAddress::new(TcpAddress::new(addr.parse().unwrap()))];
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

    use grpc::__unstable::client::name_resolution::EndpointAddress as GrpcEndpointAddress;
    use grpc::core::UnixAddress;
    use grpc::rt::test_runtime;

    use super::test_dns::FakeDns;
    use super::*;

    fn dns_target(host: &str) -> DnsTarget {
        DnsTarget {
            host: host.to_owned(),
            port: 443,
        }
    }

    fn test_dns_watches(dns: Option<Arc<dyn ResolverBuilder>>) -> DnsWatches {
        DnsWatches::new(test_runtime(), "example.com:443".to_owned(), dns)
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
        assert_eq!(err, "DNS resolution for example.com:443: SERVFAIL");

        let mut update = FakeDns::update_with_addrs(&["10.0.0.2:443"], None);
        update.endpoints.as_mut().unwrap()[0]
            .addresses
            .push(GrpcEndpointAddress::new(UnixAddress::unnamed()));
        let err = controller.update(update).unwrap_err();
        assert_eq!(
            err,
            "DNS resolution for example.com:443: expected a TCP endpoint address, got <unnamed>"
        );
        assert_eq!(
            *controller.state,
            WatchState::Ready {
                value: Arc::from([EndpointAddress {
                    host: "10.0.0.1".to_owned(),
                    port: 443,
                }]),
                note: Some(err.into()),
            }
        );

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
        let mut watches = test_dns_watches(Some(dns.clone()));
        let wakes = Arc::new(CountingWaker::default());
        let waker = Waker::from(Arc::clone(&wakes));
        let mut cx = Context::from_waker(&waker);

        // Start instance 0, drop it, then re-add the same target as instance 1.
        watches.reconcile(&required);
        assert!(!watches.poll_updates(&mut cx));
        watches.reconcile(&HashSet::new());
        watches.reconcile(&required);
        assert!(!watches.poll_updates(&mut cx));

        // A late callback neither wakes the actor nor schedules the replacement.
        dns.schedule_instance(0);
        assert_eq!(wakes.0.load(Ordering::Relaxed), 0);
        assert!(!watches.poll_updates(&mut cx));
        assert_eq!(dns.work_calls(0), 0);
        assert_eq!(dns.work_calls(1), 0);

        // The replacement can run work() without delivering an update.
        dns.schedule_instance(1);
        assert_eq!(wakes.0.load(Ordering::Relaxed), 1);
        assert!(!watches.poll_updates(&mut cx));
        assert_eq!(dns.work_calls(1), 1);
    }

    #[test]
    fn self_rescheduling_resolver_is_bounded_to_one_pass_and_wakes() {
        let dns = FakeDns::new();
        let target = dns_target("example.com");
        let mut watches = test_dns_watches(Some(dns.clone()));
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
    fn work_is_coalesced_per_resolver() {
        let dns = FakeDns::new();
        let mut watches = test_dns_watches(Some(dns.clone()));
        watches.reconcile(&HashSet::from([
            dns_target("a.example.com"),
            dns_target("b.example.com"),
        ]));
        let mut cx = Context::from_waker(Waker::noop());
        assert!(!watches.poll_updates(&mut cx));

        dns.schedule_instance(0);
        dns.schedule_instance(0);
        assert!(!watches.poll_updates(&mut cx));
        assert_eq!(dns.work_calls(0), 1);
        assert_eq!(dns.work_calls(1), 0);
    }
}
