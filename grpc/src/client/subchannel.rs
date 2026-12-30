/*
 *
 * Copyright 2025 gRPC authors.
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

use core::panic;
use std::fmt::Debug;
use std::fmt::Display;
use std::hash::Hash;
use std::ptr::addr_eq;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::Weak;
use std::time::Duration;
use std::time::Instant;

use tokio::sync::Notify;
use tokio::sync::oneshot;
use tokio::sync::watch;

use crate::StatusCodeError;
use crate::StatusError;
use crate::backoff::ExponentialBackoff;
use crate::client::CallOptions;
use crate::client::ConnectivityState;
use crate::client::Invoke;
use crate::client::InvokeOnce;
use crate::client::RequestHeaders;
use crate::client::boxed::ArcInvoker;
use crate::client::boxed::BoxInvoker;
use crate::client::boxed::BoxRecvStream;
use crate::client::boxed::BoxSendStream;
use crate::client::load_balancing::WorkData;
use crate::client::load_balancing::WorkScheduler;
use crate::client::load_balancing::producer::ProducerSet;
use crate::client::load_balancing::subchannel::Subchannel;
use crate::client::load_balancing::subchannel::SubchannelState;
use crate::client::load_balancing::subchannel::SubchannelUpdate;
use crate::client::load_balancing::subchannel::private::Sealed;
use crate::client::name_resolution::EndpointAddress;
use crate::client::stream_util::FailingRecvStream;
use crate::client::transport::ArcTransport;
use crate::client::transport::SecurityOpts;
use crate::client::transport::TransportOptions;
use crate::core::ConnectionInfo;
use crate::credentials::call::CallCredentials;
use crate::credentials::call::CallDetails;
use crate::credentials::call::ClientConnectionSecurityInfo as CallClientConnectionSecurityInfo;
use crate::credentials::client::ClientHandshakeInfo;
use crate::credentials::common::Authority;
use crate::private;
use crate::rt::GrpcRuntime;

/// The minimum connection time allowed for connection attempts; defined in
/// <https://github.com/grpc/grpc/blob/master/doc/connection-backoff.md>.
const MIN_CONNECT_TIMEOUT: Duration = Duration::from_secs(20);

struct ReadyState {
    service: BoxInvoker,
    connection_info: ConnectionInfo,
    authority: Authority,
}

enum InternalSubchannelState {
    Idle,
    Connecting,
    Ready(Arc<ReadyState>),
    TransientFailure(String),
}

impl<'a> From<&'a InternalSubchannelState> for SubchannelState {
    fn from(iss: &'a InternalSubchannelState) -> SubchannelState {
        match &iss {
            InternalSubchannelState::Idle => SubchannelState {
                connectivity_state: ConnectivityState::Idle,
                last_connection_error: None,
            },
            InternalSubchannelState::Connecting => SubchannelState {
                connectivity_state: ConnectivityState::Connecting,
                last_connection_error: None,
            },
            InternalSubchannelState::Ready(_) => SubchannelState {
                connectivity_state: ConnectivityState::Ready,
                last_connection_error: None,
            },
            InternalSubchannelState::TransientFailure(err) => SubchannelState {
                connectivity_state: ConnectivityState::TransientFailure,
                last_connection_error: Some(err.clone()),
            },
        }
    }
}

impl Display for InternalSubchannelState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Idle => write!(f, "Idle"),
            Self::Connecting => write!(f, "Connecting"),
            Self::Ready(_) => write!(f, "Ready"),
            Self::TransientFailure(_) => write!(f, "TransientFailure"),
        }
    }
}

impl Debug for InternalSubchannelState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Idle => write!(f, "Idle"),
            Self::Connecting => write!(f, "Connecting"),
            Self::Ready(_) => write!(f, "Ready"),
            Self::TransientFailure(_) => write!(f, "TransientFailure"),
        }
    }
}

impl PartialEq for InternalSubchannelState {
    fn eq(&self, other: &Self) -> bool {
        match &self {
            Self::Idle => {
                if let Self::Idle = other {
                    return true;
                }
            }
            Self::Connecting => {
                if let Self::Connecting = other {
                    return true;
                }
            }
            Self::Ready(_) => {
                if let Self::Ready(_) = other {
                    return true;
                }
            }
            Self::TransientFailure(_) => {
                if let Self::TransientFailure(_) = other {
                    return true;
                }
            }
        }
        false
    }
}

/// Starts one RPC on the connection a subchannel had when
/// [`InternalSubchannel::ready_invoker`] was called.
///
/// Holding this keeps that connection's service alive, so it must be used
/// immediately.  It is only [`InvokeOnce`], so it can't be reused.
pub(crate) struct ReadyInvoker {
    state: Arc<ReadyState>,
    call_creds: Option<Arc<dyn CallCredentials>>,
}

/// An error returned by [`InternalSubchannel::ready_invoker`] when the
/// subchannel is not READY.
#[derive(Debug)]
pub(crate) struct SubchannelNotReady;

impl InvokeOnce for ReadyInvoker {
    type SendStream = BoxSendStream;
    type RecvStream = BoxRecvStream;

    async fn invoke_once(
        self,
        mut headers: RequestHeaders,
        options: CallOptions,
    ) -> (Self::SendStream, Self::RecvStream) {
        let state = self.state;
        let fail_with = |status| -> (BoxSendStream, BoxRecvStream) {
            FailingRecvStream::new_stream_pair(status, Some(state.connection_info.clone()))
        };

        if let Some(call_creds) = self.call_creds {
            if call_creds.minimum_channel_security_level()
                > state.connection_info.security_info().security_level()
            {
                return fail_with(StatusError::new(
                    StatusCodeError::Unauthenticated,
                    "transport: cannot send secure credentials on an insecure connection",
                ));
            }

            let call_details = create_call_details(&state.authority, headers.method_name());

            let channel_sec_info = CallClientConnectionSecurityInfo::new(
                state.connection_info.security_info().security_protocol(),
                state.connection_info.security_info().security_level(),
                state.connection_info.security_info().attributes().clone(),
            );

            if let Err(s) = call_creds
                .get_metadata(&call_details, &channel_sec_info, headers.metadata_mut())
                .await
            {
                return fail_with(s.sanitize_control_plane_status(
                    "transport: received call credentials error with illegal status",
                ));
            }
        }

        state.service.invoke(headers, options).await
    }
}

impl Invoke for InternalSubchannel {
    type SendStream = BoxSendStream;
    type RecvStream = BoxRecvStream;

    async fn invoke(
        &self,
        headers: RequestHeaders,
        options: CallOptions,
    ) -> (Self::SendStream, Self::RecvStream) {
        match self.ready_invoker() {
            Ok(invoker) => invoker.invoke_once(headers, options).await,
            Err(SubchannelNotReady) => FailingRecvStream::new_stream_pair(
                StatusError::new(
                    StatusCodeError::Unavailable,
                    format!("subchannel for {} is not READY", self.address),
                ),
                None,
            ),
        }
    }
}

pub(crate) struct InternalSubchannel {
    address: EndpointAddress,
    data: Arc<Mutex<InternalSubchannelData>>,
    on_drop: Arc<Notify>,
    /// Holds all active producers on the subchannel.  Provided on get_attribute
    /// calls asking for its type.
    producer_set: ProducerSet,
}

struct InternalSubchannelData {
    address: EndpointAddress,
    state: InternalSubchannelState,
    work_scheduler: Arc<dyn WorkScheduler>,
    on_drop: Arc<Notify>,
    transport_builder: ArcTransport,
    backoff: ExponentialBackoff,
    runtime: GrpcRuntime,
    transport_options: TransportOptions,
    security_opts: SecurityOpts,
    weak_self: Weak<InternalSubchannel>,
    producer_set: ProducerSet,
}

impl InternalSubchannelData {
    fn update_state(&mut self, state: InternalSubchannelState) {
        self.state = state;
        let state: SubchannelState = (&self.state).into();

        let Some(subchannel) = self.weak_self.upgrade() else {
            return;
        };

        // Send the update directly to the subchannel's work scheduler.
        self.work_scheduler
            .schedule_work(Some(WorkData::new(SubchannelUpdate::new(
                subchannel,
                state.clone(),
            ))));

        // Update the subchannel state for the producers while the lock on this
        // data is held so that their updates are scheduled in order but after
        // the state change update.
        //
        // TODO: the above SubchannelUpdate actually travels through the work
        // queue twice because of SubchannelSharing, but producer data goes to
        // the policy directly.  So a policy can currently see producer data
        // sent after this change (e.g. health updates transitioning to
        // TRANSIENT_FAILURE) before the SubchannelUpdate for it (e.g. a
        // disconnection going IDLE).
        self.producer_set.subchannel_state(&state);
    }
}

/// The invoker given to producers.  Holds a weak subchannel reference to avoid
/// a cycle.
struct ProducerInvoker {
    subchannel: Weak<InternalSubchannel>,
}

impl Invoke for ProducerInvoker {
    type SendStream = BoxSendStream;
    type RecvStream = BoxRecvStream;

    async fn invoke(
        &self,
        headers: RequestHeaders,
        options: CallOptions,
    ) -> (Self::SendStream, Self::RecvStream) {
        let Some(subchannel) = self.subchannel.upgrade() else {
            return FailingRecvStream::new_stream_pair(
                StatusError::new(StatusCodeError::Unavailable, "subchannel was shut down"),
                None,
            );
        };
        subchannel.invoke(headers, options).await
    }
}

impl Sealed for InternalSubchannel {}

impl Subchannel for InternalSubchannel {
    fn address(&self) -> EndpointAddress {
        self.address.clone()
    }

    fn get_attribute_dyn(&self, id: std::any::TypeId) -> Option<&dyn std::any::Any> {
        if id == std::any::TypeId::of::<ProducerSet>() {
            return Some(&self.producer_set);
        }
        None
    }

    fn connect(&self) {
        begin_connecting_if_idle(self.data.clone());
    }
}

impl Eq for InternalSubchannel {}

impl Hash for InternalSubchannel {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.address.hash(state);
    }
}

impl PartialEq for InternalSubchannel {
    fn eq(&self, other: &Self) -> bool {
        addr_eq(self, other)
    }
}

impl InternalSubchannel {
    /// Returns an invoker for the subchannel's current connection, or an error
    /// if the subchannel is not READY.
    pub(crate) fn ready_invoker(&self) -> Result<ReadyInvoker, SubchannelNotReady> {
        let data = self.data.lock().unwrap();
        let InternalSubchannelState::Ready(state) = &data.state else {
            return Err(SubchannelNotReady);
        };
        Ok(ReadyInvoker {
            state: state.clone(),
            call_creds: data
                .security_opts
                .credentials
                .get_call_credentials(private::UnstableToken)
                .cloned(),
        })
    }

    pub(super) fn new_arc(
        address: EndpointAddress,
        transport: ArcTransport,
        backoff: ExponentialBackoff,
        runtime: GrpcRuntime,
        mut security_opts: SecurityOpts,
        work_scheduler: Arc<dyn WorkScheduler>,
        health_service_name: watch::Receiver<Option<String>>,
    ) -> Arc<dyn Subchannel> {
        let on_drop = Arc::new(Notify::new());
        // Make the address's attributes available to the credentials during
        // the handshake, e.g. so they can decide how to secure the connection
        // based on data attached by the resolver or LB policies.
        security_opts.handshake_info = ClientHandshakeInfo::new(address.attributes.clone());
        let this = Arc::new_cyclic(|weak_self: &Weak<Self>| {
            let producer_set = ProducerSet::new(
                SubchannelState::idle(),
                ArcInvoker::new(ProducerInvoker {
                    subchannel: weak_self.clone(),
                }),
                address.clone(),
                runtime.clone(),
                health_service_name,
            );
            Self {
                address: address.clone(),
                on_drop: on_drop.clone(),
                producer_set: producer_set.clone(),
                data: Arc::new(Mutex::new(InternalSubchannelData {
                    address,
                    transport_builder: transport,
                    backoff,
                    weak_self: weak_self.clone(),
                    runtime,
                    state: InternalSubchannelState::Idle,
                    work_scheduler,
                    on_drop,
                    transport_options: TransportOptions::default(), // TODO: should be configurable
                    security_opts,
                    producer_set,
                })),
            }
        });
        // Do not report the initial state; the initial state is returned
        // synchronously.
        this
    }

    pub(super) fn address(&self) -> EndpointAddress {
        self.address.clone()
    }
}

fn move_to_idle(data: &Arc<Mutex<InternalSubchannelData>>) {
    data.lock()
        .unwrap()
        .update_state(InternalSubchannelState::Idle);
}

// Starts connecting in the background and manages the full lifecycle of the
// subchannel until it returns back to idle in that background task.
fn begin_connecting_if_idle(data: Arc<Mutex<InternalSubchannelData>>) {
    let mut data_locked = data.lock().unwrap();
    if data_locked.state != InternalSubchannelState::Idle {
        return;
    }
    data_locked.update_state(InternalSubchannelState::Connecting);

    // Backoff is measured from the start of a connection attempt, so attempts
    // that take longer than their backoff go IDLE and may be retried
    // immediately.
    let backoff = data_locked.backoff.backoff_duration();
    // When to return to IDLE if the connection attempt fails.
    let attempt_end_time = data_locked.runtime.now() + backoff;
    let connect_timeout = backoff.max(MIN_CONNECT_TIMEOUT);

    let transport_builder = data_locked.transport_builder.clone();
    let address = data_locked.address.clone();
    let runtime = data_locked.runtime.clone();
    let on_drop = data_locked.on_drop.clone();
    let transport_opts = data_locked.transport_options.clone();
    let security_opts = data_locked.security_opts.clone();
    drop(data_locked);

    runtime.clone().spawn(Box::pin(async move {
        tokio::select! {
            _ = runtime.sleep(connect_timeout) => {
                move_to_transient_failure(data, "connect timeout expired".into(), attempt_end_time).await;
            }
            _ = on_drop.notified() => {
            }
            result = transport_builder.connect(&address.address, runtime, &security_opts, &transport_opts) => {
                    match result {
                        Ok((service, connection_info, disconnection_listener)) => {
                            move_to_ready(data, Arc::new(ReadyState{
                                service,
                                connection_info,
                                authority: security_opts.authority}), disconnection_listener).await;
                        }
                        Err(e) => {
                            move_to_transient_failure(data, e, attempt_end_time).await;
                        }
                    }
            },
        }
    }));
}

// Sets the state to ready and then waits until the subchannel is dropped or
// the connection is lost.  Moves to idle upon connection loss.
async fn move_to_ready(
    data: Arc<Mutex<InternalSubchannelData>>,
    svc: Arc<ReadyState>,
    closed_rx: oneshot::Receiver<Result<(), String>>,
) {
    let on_drop;
    {
        let mut data = data.lock().unwrap();
        // Reset connection backoff upon successfully moving to ready.
        data.backoff.reset();
        on_drop = data.on_drop.clone();
        data.update_state(InternalSubchannelState::Ready(svc.clone()));
    }
    // TODO(easwars): Does it make sense for disconnected() to return an
    // error string containing information about why the connection
    // terminated? But what can we do with that error other than logging
    // it, which the transport can do as well?
    tokio::select! {
        _ = on_drop.notified() => {}
        e = closed_rx => {
            eprintln!("Transport closed: {e:?}");
            move_to_idle(&data);
        }
    }
}

// Sets the state to transient failure and then waits until the subchannel is
// dropped or the backoff expires at `wait_until`.  Moves to idle upon backoff
// expiry.
async fn move_to_transient_failure(
    data: Arc<Mutex<InternalSubchannelData>>,
    err: String,
    wait_until: Instant,
) {
    let on_drop;
    let backoff_fut;
    {
        let mut data = data.lock().unwrap();
        on_drop = data.on_drop.clone();
        let now = data.runtime.now();
        backoff_fut = data
            .runtime
            .sleep(wait_until.saturating_duration_since(now));
        data.update_state(InternalSubchannelState::TransientFailure(err.clone()));
    }
    tokio::select! {
        _ = on_drop.notified() => {}
        _ = backoff_fut => {
            move_to_idle(&data);
        }
    }
}

impl Drop for InternalSubchannel {
    fn drop(&mut self) {
        self.on_drop.notify_waiters();
    }
}

fn create_call_details(authority: &Authority, full_method: &str) -> CallDetails {
    let (service, method) = full_method.rsplit_once('/').unwrap_or((full_method, ""));
    let host_port = authority.host_port_string();
    let host = if authority.port() == Some(443) {
        host_port.strip_suffix(":443").unwrap_or(&host_port)
    } else {
        &host_port
    };

    CallDetails::new(format!("https://{}{}", host, service), method.to_string())
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;
    use std::future::pending;
    use std::net::Ipv4Addr;
    use std::net::SocketAddr;

    use tokio::sync::mpsc;

    use super::*;
    use crate::backoff::BackoffConfig;
    use crate::client::transport::Transport;
    use crate::core::ArcAddress;
    use crate::core::TcpAddress;
    use crate::credentials::LocalChannelCredentials;
    use crate::credentials::SecurityInfo;
    use crate::rt::test_runtime;

    /// What a [`FakeTransport`] does with a connection attempt.
    enum Attempt {
        Fail,
        Hang,
        /// Connects, then disconnects immediately.
        Succeed,
    }

    /// An [`Invoke`] for connections that are never used for RPCs.
    struct UnusedInvoker;

    impl Invoke for UnusedInvoker {
        type SendStream = BoxSendStream;
        type RecvStream = BoxRecvStream;

        async fn invoke(
            &self,
            _headers: RequestHeaders,
            _options: CallOptions,
        ) -> (Self::SendStream, Self::RecvStream) {
            unreachable!("no RPCs are started")
        }
    }

    /// Reports the start time of each connection attempt to `started`, whose
    /// outcomes are taken from `attempts`.  Hangs once there are none left.
    struct FakeTransport {
        attempts: Mutex<VecDeque<Attempt>>,
        started: mpsc::UnboundedSender<Instant>,
    }

    impl Transport for FakeTransport {
        type Address = TcpAddress;
        type Service = UnusedInvoker;

        async fn connect(
            &self,
            address: &TcpAddress,
            runtime: GrpcRuntime,
            _security_opts: &SecurityOpts,
            _opts: &TransportOptions,
        ) -> Result<
            (
                Self::Service,
                ConnectionInfo,
                oneshot::Receiver<Result<(), String>>,
            ),
            String,
        > {
            let _ = self.started.send(runtime.now());
            let attempt = self.attempts.lock().unwrap().pop_front();
            match attempt {
                Some(Attempt::Fail) => Err("connection refused".to_string()),
                Some(Attempt::Hang) | None => pending().await,
                Some(Attempt::Succeed) => {
                    let (tx, rx) = oneshot::channel();
                    let _ = tx.send(Ok(()));
                    let address = ArcAddress::new(*address);
                    let info =
                        ConnectionInfo::new(address.clone(), address, SecurityInfo::new("fake"));
                    Ok((UnusedInvoker, info, rx))
                }
            }
        }
    }

    /// Reconnects the subchannel whenever it becomes IDLE.
    #[derive(Debug)]
    struct ReconnectingWorkScheduler;

    impl WorkScheduler for ReconnectingWorkScheduler {
        fn schedule_work(&self, data: Option<WorkData>) {
            let Some(Ok(update)) = data.map(|d| d.downcast::<SubchannelUpdate>()) else {
                return;
            };
            if update.state.connectivity_state == ConnectivityState::Idle {
                // Subchannels hold a lock while scheduling work.
                tokio::spawn(async move { update.subchannel.connect() });
            }
        }
    }

    /// Connects a subchannel whose backoffs are 1s, 2s, 4s, ..., 60s, and
    /// returns the times between the starts of its connection attempts, one for
    /// each of `attempts`.
    async fn delays_between(attempts: impl IntoIterator<Item = Attempt>) -> Vec<Duration> {
        let attempts: VecDeque<_> = attempts.into_iter().collect();
        let num_attempts = attempts.len();
        let (tx, mut rx) = mpsc::unbounded_channel();
        let backoff = ExponentialBackoff::new(BackoffConfig {
            base_delay: Duration::from_secs(1),
            multiplier: 2.0,
            jitter: 0.0,
            max_delay: Duration::from_secs(60),
        })
        .unwrap();
        let subchannel = InternalSubchannel::new_arc(
            EndpointAddress::new(TcpAddress::new(SocketAddr::from((Ipv4Addr::LOCALHOST, 1)))),
            ArcTransport::new(FakeTransport {
                attempts: Mutex::new(attempts),
                started: tx,
            }),
            backoff,
            test_runtime(),
            SecurityOpts {
                credentials: Arc::new(LocalChannelCredentials::new()),
                authority: Authority::new("localhost", None),
                handshake_info: ClientHandshakeInfo::default(),
            },
            Arc::new(ReconnectingWorkScheduler),
            watch::channel(None).1,
        );
        subchannel.connect();

        let mut delays = Vec::new();
        let mut previous = rx.recv().await.unwrap();
        for _ in 0..num_attempts {
            let start = rx.recv().await.unwrap();
            // Ignore the timer's granularity of 1ms.
            delays.push(Duration::from_secs((start - previous).as_secs()));
            previous = start;
        }
        delays
    }

    fn secs(secs: impl IntoIterator<Item = u64>) -> Vec<Duration> {
        secs.into_iter().map(Duration::from_secs).collect()
    }

    #[tokio::test(start_paused = true)]
    async fn failed_connection_attempts_back_off_exponentially() {
        let delays = delays_between((0..8).map(|_| Attempt::Fail)).await;
        assert_eq!(delays, secs([1, 2, 4, 8, 16, 32, 60, 60]));
    }

    #[tokio::test(start_paused = true)]
    async fn successful_connection_resets_backoff() {
        let delays = delays_between([
            Attempt::Fail,
            Attempt::Fail,
            Attempt::Succeed,
            Attempt::Fail,
            Attempt::Fail,
        ])
        .await;
        // The lost connection is retried without a delay.
        assert_eq!(delays, secs([1, 2, 0, 1, 2]));
    }

    #[tokio::test(start_paused = true)]
    async fn connect_timeout_counts_toward_backoff() {
        let delays = delays_between((0..7).map(|_| Attempt::Hang)).await;
        // Attempts time out after the longer of 20s and their backoff, and are
        // then retried immediately, since the backoff has already passed.
        assert_eq!(delays, secs([20, 20, 20, 20, 20, 32, 60]));
    }

    #[test]
    fn test_create_call_details() {
        let authority = Authority::new("localhost", None);
        let details = create_call_details(&authority, "/service/method");
        assert_eq!(details.service_url(), "https://localhost/service");
        assert_eq!(details.method_name(), "method");

        let authority = Authority::new("localhost", Some(50051));
        let details = create_call_details(&authority, "/service/method");
        assert_eq!(details.service_url(), "https://localhost:50051/service");
        assert_eq!(details.method_name(), "method");

        let authority = Authority::new("localhost", Some(443));
        let details = create_call_details(&authority, "/service/method");
        assert_eq!(details.service_url(), "https://localhost/service");
        assert_eq!(details.method_name(), "method");

        let authority = Authority::new("::1", Some(50051));
        let details = create_call_details(&authority, "/service/method");
        assert_eq!(details.service_url(), "https://[::1]:50051/service");
        assert_eq!(details.method_name(), "method");

        let authority = Authority::new("::1", Some(443));
        let details = create_call_details(&authority, "/service/method");
        assert_eq!(details.service_url(), "https://[::1]/service");
        assert_eq!(details.method_name(), "method");

        let authority = Authority::new("::1", None);
        let details = create_call_details(&authority, "/service/method");
        assert_eq!(details.service_url(), "https://[::1]/service");
        assert_eq!(details.method_name(), "method");
    }
}
