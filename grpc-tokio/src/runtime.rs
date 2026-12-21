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

use std::future::Future;
use std::io;
use std::net::IpAddr;
use std::net::SocketAddr;
use std::pin::Pin;
use std::task::Context;
use std::task::Poll;
use std::time::Duration;
use std::time::Instant;

use grpc::__unstable::UnstableTrait;
use grpc::__unstable::rt::BoxEndpoint;
use grpc::__unstable::rt::BoxFuture;
use grpc::__unstable::rt::DnsResolver;
use grpc::__unstable::rt::EndpointListener;
use grpc::__unstable::rt::GrpcEndpoint;
use grpc::__unstable::rt::ResolverOptions;
use grpc::__unstable::rt::Runtime;
use grpc::__unstable::rt::StreamEndpoint;
use grpc::__unstable::rt::TcpOptions;
#[cfg(unix)]
use grpc::__unstable::rt::UnixSocketOptions;
use grpc::core::ArcAddress;
use grpc::core::TcpAddress;
use grpc::rt::BoxedTaskHandle;
use grpc::rt::Sleep;
use grpc::rt::TaskHandle;
use tokio::net::TcpStream;
use tokio::runtime::Handle;
use tokio::task::JoinHandle;
use tokio::time::sleep;

#[cfg(feature = "dns")]
use crate::hickory_resolver;
#[cfg(unix)]
use crate::unix;

/// A DNS resolver that uses tokio::net::lookup_host for resolution. It only
/// supports host lookups.
#[cfg(any(test, not(feature = "dns")))]
pub(crate) struct TokioDefaultDnsResolver {
    _priv: (),
}

#[cfg(any(test, not(feature = "dns")))]
#[grpc::async_trait]
impl DnsResolver for TokioDefaultDnsResolver {
    async fn lookup_host_name(&self, name: &str) -> Result<Vec<IpAddr>, String> {
        let name_with_port = match name.parse::<IpAddr>() {
            Ok(ip) => SocketAddr::new(ip, 0).to_string(),
            Err(_) => format!("{name}:0"),
        };
        let ips = tokio::net::lookup_host(name_with_port)
            .await
            .map_err(|err| err.to_string())?
            .map(|socket_addr| socket_addr.ip())
            .collect();
        Ok(ips)
    }

    async fn lookup_txt(&self, _name: &str) -> Result<Vec<String>, String> {
        Err("TXT record lookup unavailable. Enable the optional 'dns' feature to enable service config lookups.".to_string())
    }
}

#[cfg(any(test, not(feature = "dns")))]
impl TokioDefaultDnsResolver {
    pub(crate) fn new(opts: ResolverOptions) -> Result<Self, String> {
        if opts.server_addr().is_some() {
            return Err("Custom DNS servers are not supported, enable optional feature 'dns' to enable support.".to_string());
        }
        Ok(TokioDefaultDnsResolver { _priv: () })
    }
}

/// A gRPC [`Runtime`] backed by a specific [Tokio](https://tokio.rs) runtime.
///
/// All tasks, timers, and I/O are bound to the runtime identified by `handle`,
/// regardless of which thread or executor calls into gRPC. The runtime must
/// have the IO and time drivers enabled.
#[derive(Debug)]
pub(crate) struct TokioRuntime {
    handle: Handle,
}

impl TokioRuntime {
    pub(crate) fn new(handle: Handle) -> Self {
        Self { handle }
    }
}

pin_project_lite::pin_project! {
    /// Polls `fut` within the context of the Tokio runtime identified by
    /// `handle`.
    ///
    /// Tokio registers sockets and timers with the runtime that is current
    /// when they are created or first polled, and some libraries (e.g.
    /// hickory) spawn tasks onto the current runtime. Wrapping a future in
    /// `InRuntime` binds all of that to `handle`'s runtime, so the future can
    /// be polled from any thread or executor.
    pub(crate) struct InRuntime<F> {
        handle: Handle,
        #[pin]
        fut: F,
    }
}

impl<F> InRuntime<F> {
    pub(crate) fn new(handle: Handle, fut: F) -> Self {
        Self { handle, fut }
    }
}

impl<F: Future> Future for InRuntime<F> {
    type Output = F::Output;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<F::Output> {
        let this = self.project();
        let _guard = this.handle.enter();
        this.fut.poll(cx)
    }
}

/// Runs a [`DnsResolver`]'s lookups within the context of a specific Tokio
/// runtime.
struct InRuntimeDnsResolver<R> {
    handle: Handle,
    inner: R,
}

#[grpc::async_trait]
impl<R: DnsResolver> DnsResolver for InRuntimeDnsResolver<R> {
    async fn lookup_host_name(&self, name: &str) -> Result<Vec<IpAddr>, String> {
        InRuntime::new(self.handle.clone(), self.inner.lookup_host_name(name)).await
    }

    async fn lookup_txt(&self, name: &str) -> Result<Vec<String>, String> {
        InRuntime::new(self.handle.clone(), self.inner.lookup_txt(name)).await
    }
}

/// Wraps a Tokio [`JoinHandle`] as a [`TaskHandle`].
struct TokioTaskHandle(JoinHandle<()>);

impl UnstableTrait for TokioTaskHandle {}

impl TaskHandle for TokioTaskHandle {
    fn abort(&self) {
        self.0.abort();
    }
}

pin_project_lite::pin_project! {
    /// Wraps a Tokio [`Sleep`](tokio::time::Sleep) future as a [`Sleep`].
    struct TokioSleep {
        #[pin]
        inner: tokio::time::Sleep,
    }
}

impl Future for TokioSleep {
    type Output = ();

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        self.project().inner.poll(cx)
    }
}

impl UnstableTrait for TokioSleep {}

impl Sleep for TokioSleep {}

impl Runtime for TokioRuntime {
    fn spawn(&self, task: Pin<Box<dyn Future<Output = ()> + Send + 'static>>) -> BoxedTaskHandle {
        Box::new(TokioTaskHandle(self.handle.spawn(task)))
    }

    fn get_dns_resolver(&self, opts: ResolverOptions) -> Result<Box<dyn DnsResolver>, String> {
        let _guard = self.handle.enter();
        #[cfg(feature = "dns")]
        let inner = hickory_resolver::DnsResolver::new(opts)?;
        #[cfg(not(feature = "dns"))]
        let inner = TokioDefaultDnsResolver::new(opts)?;
        Ok(Box::new(InRuntimeDnsResolver {
            handle: self.handle.clone(),
            inner,
        }))
    }

    fn sleep(&self, duration: Duration) -> Pin<Box<dyn Sleep>> {
        // A Tokio timer is bound to the runtime that is current when it is
        // created.
        let _guard = self.handle.enter();
        Box::pin(TokioSleep {
            inner: tokio::time::sleep(duration),
        })
    }

    fn now(&self) -> Instant {
        // Use tokio's clock so that a paused/advanced test clock is respected.
        let _guard = self.handle.enter();
        tokio::time::Instant::now().into_std()
    }

    fn tcp_stream(
        &self,
        target: SocketAddr,
        opts: TcpOptions,
    ) -> BoxFuture<Result<BoxEndpoint, String>> {
        Box::pin(InRuntime::new(self.handle.clone(), async move {
            let stream = TcpStream::connect(target)
                .await
                .map_err(|err| err.to_string())?;
            stream
                .set_nodelay(opts.enable_nodelay())
                .map_err(|err| err.to_string())?;
            if let Some(duration) = opts.keepalive() {
                let sock_ref = socket2::SockRef::from(&stream);
                let mut ka = socket2::TcpKeepalive::new();
                ka = ka.with_time(duration);
                sock_ref
                    .set_tcp_keepalive(&ka)
                    .map_err(|err| err.to_string())?;
            }
            let stream: Box<dyn GrpcEndpoint> = Box::new(tcp_endpoint(stream)?);
            Ok(stream)
        }))
    }

    #[cfg(unix)]
    fn unix_stream(
        &self,
        path: std::path::PathBuf,
        _opts: UnixSocketOptions,
    ) -> BoxFuture<Result<Box<dyn GrpcEndpoint>, String>> {
        Box::pin(InRuntime::new(self.handle.clone(), unix::connect(path)))
    }

    fn tcp_listener_from_std(
        &self,
        listener: std::net::TcpListener,
    ) -> Result<Box<dyn EndpointListener>, String> {
        ensure_stream_socket(socket2::SockRef::from(&listener))?;
        listener.set_nonblocking(true).map_err(|e| e.to_string())?;
        // Registering with the reactor requires the runtime's context.
        let listener = {
            let _guard = self.handle.enter();
            tokio::net::TcpListener::from_std(listener).map_err(|e| e.to_string())?
        };
        let local_addr = ArcAddress::new(TcpAddress::new(
            listener.local_addr().map_err(|e| e.to_string())?,
        ));
        Ok(Box::new(TokioTcpListener {
            listener,
            local_addr,
            handle: self.handle.clone(),
        }))
    }

    #[cfg(unix)]
    fn unix_listener_from_std(
        &self,
        listener: std::os::unix::net::UnixListener,
    ) -> Result<Box<dyn EndpointListener>, String> {
        use grpc::core::UnixAddress;

        ensure_stream_socket(socket2::SockRef::from(&listener))?;
        listener.set_nonblocking(true).map_err(|e| e.to_string())?;
        // Registering with the reactor requires the runtime's context.
        let listener = {
            let _guard = self.handle.enter();
            tokio::net::UnixListener::from_std(listener).map_err(|e| e.to_string())?
        };
        let local_addr = listener.local_addr().map_err(|e| e.to_string())?;
        let local_addr = ArcAddress::new(UnixAddress::from_socket_addr(&local_addr.into()));
        Ok(Box::new(unix::TokioUnixListener {
            listener,
            local_addr,
            handle: self.handle.clone(),
        }))
    }
}

/// Creates an endpoint for a connected TCP stream.
fn tcp_endpoint(stream: TcpStream) -> Result<StreamEndpoint<TcpStream>, String> {
    let local_addr = stream.local_addr().map_err(|err| err.to_string())?;
    let peer_addr = stream.peer_addr().map_err(|err| err.to_string())?;
    Ok(StreamEndpoint::new(
        stream,
        ArcAddress::new(TcpAddress::new(local_addr)),
        ArcAddress::new(TcpAddress::new(peer_addr)),
    ))
}

/// Returns an error unless `socket` is a `SOCK_STREAM` socket.
///
/// `accept` on any other socket type fails persistently with `EOPNOTSUPP`,
/// which [`classify_accept_error`] treats as a per-connection error, so
/// adopting such a socket would make [`accept_with_retry`] spin.
fn ensure_stream_socket(socket: socket2::SockRef<'_>) -> Result<(), String> {
    let ty = socket.r#type().map_err(|e| e.to_string())?;
    if ty != socket2::Type::STREAM {
        return Err(format!("listener socket type is {ty:?}, not SOCK_STREAM"));
    }
    Ok(())
}

/// How [`accept_with_retry`] backs off after accept failures that aren't
/// per-connection.
pub(crate) struct AcceptRetryPolicy {
    /// Delay after the first such failure.
    initial_backoff: Duration,
    /// Upper bound on the delay between retries.
    max_backoff: Duration,
}

/// Policy used by the tokio TCP and Unix listeners.
pub(crate) const TOKIO_ACCEPT_RETRY_POLICY: AcceptRetryPolicy = AcceptRetryPolicy {
    initial_backoff: Duration::from_millis(5),
    max_backoff: Duration::from_secs(1),
};

/// Classification of an error returned by `accept`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AcceptErrorKind {
    /// Affects only one pending connection (or transient syscall interruption);
    /// retry immediately without advancing or resetting back-off.
    PerConnection,
    /// Process or system is out of resources (file descriptors, memory, or
    /// socket buffers); back off to avoid spinning.
    ResourceExhausted,
    /// Unclassified error; back off conservatively so a persistent error
    /// cannot spin the CPU.
    Unknown,
}

/// Classifies an `accept` error for [`accept_with_retry`].
///
/// Linux `accept(2)` passes already-pending network errors on the new socket as
/// errors from `accept()` itself; those affect only that connection and must be
/// retried immediately so a client cannot stall the listener. Resource
/// exhaustion errors leave the connection in the backlog and require back-off
/// to avoid spinning the CPU.
fn classify_accept_error(err: &io::Error) -> AcceptErrorKind {
    match err.kind() {
        io::ErrorKind::ConnectionAborted
        | io::ErrorKind::ConnectionRefused
        | io::ErrorKind::ConnectionReset
        | io::ErrorKind::Interrupted
        // Tokio's `accept` converts `WouldBlock` into `Poll::Pending` so this
        // is not expected as a result; we retry immediately in case it is ever
        // returned.
        | io::ErrorKind::WouldBlock
        | io::ErrorKind::NetworkDown
        | io::ErrorKind::NetworkUnreachable
        | io::ErrorKind::HostUnreachable => return AcceptErrorKind::PerConnection,
        io::ErrorKind::OutOfMemory => return AcceptErrorKind::ResourceExhausted,
        // `Unsupported` is deliberately not matched: std uses it for persistent
        // errors (e.g. `ENOSYS`) and for per-connection errors (only
        // `EOPNOTSUPP`; handled separately below).
        _ => {}
    }

    #[cfg(unix)]
    if let Some(code) = err.raw_os_error() {
        match code {
            // `EOPNOTSUPP` can be persistent for listeners that are not
            // `SOCK_STREAM`, but our `*_listener_from_std` methods reject such
            // sockets, so it must be a pending error on the new connection when
            // we encounter it.
            libc::EPROTO | libc::ENOPROTOOPT | libc::EOPNOTSUPP => {
                return AcceptErrorKind::PerConnection;
            }
            #[cfg(any(target_os = "linux", target_os = "android"))]
            libc::EHOSTDOWN | libc::ENONET => return AcceptErrorKind::PerConnection,
            libc::EMFILE | libc::ENFILE | libc::ENOBUFS => {
                return AcceptErrorKind::ResourceExhausted;
            }
            _ => {}
        }
    }

    AcceptErrorKind::Unknown
}

/// Calls `accept` until it succeeds.
///
/// Per-connection errors are retried immediately without changing the current
/// back-off. Resource exhaustion and unknown errors are retried with
/// exponential back-off, as configured by `policy`, without limit.
// TODO: Every accept error is retried, because there's no simple cross-platform way
// to tell retryable errors from permanent ones. Following other Rust servers is our
// best guess for now.
pub(crate) async fn accept_with_retry<T, F, Fut>(policy: &AcceptRetryPolicy, mut accept: F) -> T
where
    F: FnMut() -> Fut,
    Fut: Future<Output = io::Result<T>>,
{
    let mut backoff = policy.initial_backoff;
    loop {
        let err = match accept().await {
            Ok(accepted) => return accepted,
            Err(err) => err,
        };
        match classify_accept_error(&err) {
            AcceptErrorKind::PerConnection => continue,
            AcceptErrorKind::ResourceExhausted | AcceptErrorKind::Unknown => {
                // TODO: log errors that cause back-off once grpc-tokio has a
                // logging dependency.
            }
        }
        sleep(backoff).await;
        backoff = backoff.saturating_mul(2).min(policy.max_backoff);
    }
}

/// Wraps `tokio::net::TcpListener` as an [`EndpointListener`](EndpointListener).
struct TokioTcpListener {
    listener: tokio::net::TcpListener,
    /// Determined when adopting the listener, so that fails if it can't be read.
    local_addr: ArcAddress,
    /// The runtime that `accept` runs within.
    handle: Handle,
}

#[grpc::async_trait]
impl EndpointListener for TokioTcpListener {
    async fn accept(&self) -> Result<Box<dyn GrpcEndpoint>, String> {
        // `accept` returns `peer_addr` because looking it up again could fail
        // if the client has already reset the connection.
        let accept = accept_with_retry(&TOKIO_ACCEPT_RETRY_POLICY, || async {
            loop {
                let (stream, peer_addr) = self.listener.accept().await?;
                // Failing to read the local address only concerns this
                // connection (e.g. the peer already reset it), so drop it and
                // accept the next one immediately.  Its error must not reach
                // `accept_with_retry`, which could back off and stall the
                // listener for everyone.
                if let Ok(local_addr) = stream.local_addr() {
                    return Ok((stream, local_addr, peer_addr));
                }
            }
        });
        let (stream, local_addr, peer_addr) = InRuntime::new(self.handle.clone(), accept).await;
        Ok(Box::new(StreamEndpoint::new(
            stream,
            ArcAddress::new(TcpAddress::new(local_addr)),
            ArcAddress::new(TcpAddress::new(peer_addr)),
        )))
    }

    fn local_address(&self) -> &ArcAddress {
        &self.local_addr
    }
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;
    use std::future::Ready;
    use std::future::ready;
    use std::io;
    use std::net::TcpListener;
    use std::sync::mpsc;
    use std::time::Duration;

    use grpc::__unstable::rt::TcpOptions;
    use grpc::core::TcpAddress;
    use tokio::runtime::Handle;

    use super::AcceptErrorKind;
    use super::AcceptRetryPolicy;
    use super::DnsResolver;
    use super::ResolverOptions;
    use super::Runtime;
    use super::TokioDefaultDnsResolver;
    use super::TokioRuntime;
    use super::accept_with_retry;
    use super::classify_accept_error;

    const TEST_POLICY: AcceptRetryPolicy = AcceptRetryPolicy {
        initial_backoff: Duration::from_millis(10),
        max_backoff: Duration::from_millis(40),
    };

    /// Any unclassified error, retried with back-off.
    fn other() -> io::Result<u32> {
        Err(io::Error::other("unexpected accept error"))
    }

    /// Every per-connection error that must retry immediately without changing back-off.
    fn per_connection_errors() -> Vec<io::Error> {
        #[allow(unused_mut)]
        let mut errors = vec![
            io::Error::from(io::ErrorKind::ConnectionAborted),
            io::Error::from(io::ErrorKind::ConnectionRefused),
            io::Error::from(io::ErrorKind::ConnectionReset),
            io::Error::from(io::ErrorKind::Interrupted),
            io::Error::from(io::ErrorKind::WouldBlock),
            io::Error::from(io::ErrorKind::NetworkDown),
            io::Error::from(io::ErrorKind::NetworkUnreachable),
            io::Error::from(io::ErrorKind::HostUnreachable),
        ];
        #[cfg(unix)]
        errors.extend([
            io::Error::from_raw_os_error(libc::ENETDOWN),
            io::Error::from_raw_os_error(libc::EPROTO),
            io::Error::from_raw_os_error(libc::ENOPROTOOPT),
            io::Error::from_raw_os_error(libc::EHOSTUNREACH),
            io::Error::from_raw_os_error(libc::EOPNOTSUPP),
            io::Error::from_raw_os_error(libc::ENETUNREACH),
        ]);
        #[cfg(any(target_os = "linux", target_os = "android"))]
        errors.extend([
            io::Error::from_raw_os_error(libc::EHOSTDOWN),
            io::Error::from_raw_os_error(libc::ENONET),
        ]);
        errors
    }

    /// Every resource exhaustion error that must trigger exponential back-off.
    fn resource_exhaustion_errors() -> Vec<io::Error> {
        #[allow(unused_mut)]
        let mut errors = vec![io::Error::from(io::ErrorKind::OutOfMemory)];
        #[cfg(unix)]
        errors.extend([
            io::Error::from_raw_os_error(libc::EMFILE),
            io::Error::from_raw_os_error(libc::ENFILE),
            io::Error::from_raw_os_error(libc::ENOBUFS),
            io::Error::from_raw_os_error(libc::ENOMEM),
        ]);
        errors
    }

    /// Runs `accept_with_retry` with `TEST_POLICY` over `script` and returns the
    /// result, the number of `accept` calls, and the virtual time that passed.
    async fn run_script(script: Vec<io::Result<u32>>) -> (u32, usize, Duration) {
        let mut script = VecDeque::from(script);
        let mut calls = 0;
        let runtime = TokioRuntime::new(Handle::current());
        let start = runtime.now();
        let result = accept_with_retry(&TEST_POLICY, || -> Ready<io::Result<u32>> {
            calls += 1;
            ready(script.pop_front().expect("script exhausted"))
        })
        .await;
        (result, calls, runtime.now() - start)
    }

    #[test]
    fn classify_accept_error_distinguishes_categories() {
        for err in per_connection_errors() {
            assert_eq!(
                classify_accept_error(&err),
                AcceptErrorKind::PerConnection,
                "expected PerConnection for {err:?}",
            );
        }
        for err in resource_exhaustion_errors() {
            assert_eq!(
                classify_accept_error(&err),
                AcceptErrorKind::ResourceExhausted,
                "expected ResourceExhausted for {err:?}",
            );
        }
        #[allow(unused_mut)]
        let mut unknown = vec![
            io::Error::other("unexpected"),
            io::Error::from(io::ErrorKind::InvalidInput),
            io::Error::from(io::ErrorKind::PermissionDenied),
            // Unsupported also covers persistent errors such as ENOSYS.
            io::Error::from(io::ErrorKind::Unsupported),
        ];
        #[cfg(unix)]
        unknown.push(io::Error::from_raw_os_error(libc::ENOSYS));
        for err in unknown {
            assert_eq!(
                classify_accept_error(&err),
                AcceptErrorKind::Unknown,
                "expected Unknown for {err:?}",
            );
        }
    }

    #[tokio::test(start_paused = true)]
    async fn accept_with_retry_returns_first_success() {
        let (result, calls, elapsed) = run_script(vec![Ok(1)]).await;

        assert_eq!(result, 1);
        assert_eq!(calls, 1);
        assert_eq!(elapsed, Duration::ZERO);
    }

    #[tokio::test(start_paused = true)]
    async fn accept_with_retry_retries_connection_errors_immediately() {
        let errors = per_connection_errors();
        let expected_calls = errors.len() + 1;
        let mut script: Vec<io::Result<u32>> = errors.into_iter().map(Err).collect();
        script.push(Ok(1));

        let (result, calls, elapsed) = run_script(script).await;

        assert_eq!(result, 1);
        assert_eq!(calls, expected_calls);
        assert_eq!(elapsed, Duration::ZERO);
    }

    #[tokio::test(start_paused = true)]
    async fn accept_with_retry_backs_off_on_resource_errors() {
        for err in resource_exhaustion_errors() {
            let desc = format!("{err:?}");
            let (result, calls, elapsed) = run_script(vec![Err(err), Ok(1)]).await;

            assert_eq!(result, 1, "failed for {desc}");
            assert_eq!(calls, 2, "failed for {desc}");
            assert_eq!(elapsed, Duration::from_millis(10), "failed for {desc}");
        }
    }

    #[tokio::test(start_paused = true)]
    async fn accept_with_retry_backs_off_exponentially() {
        let (result, calls, elapsed) = run_script(vec![other(), other(), Ok(1)]).await;

        assert_eq!(result, 1);
        assert_eq!(calls, 3);
        assert_eq!(elapsed, Duration::from_millis(10 + 20));
    }

    #[tokio::test(start_paused = true)]
    async fn accept_with_retry_caps_backoff() {
        let (result, calls, elapsed) =
            run_script(vec![other(), other(), other(), other(), Ok(1)]).await;

        assert_eq!(result, 1);
        assert_eq!(calls, 5);
        assert_eq!(elapsed, Duration::from_millis(10 + 20 + 40 + 40));
    }

    #[tokio::test(start_paused = true)]
    async fn accept_with_retry_connection_error_preserves_backoff() {
        for err in per_connection_errors() {
            let desc = format!("{err:?}");
            let script = vec![other(), other(), Err(err), other(), Ok(1)];

            let (result, calls, elapsed) = run_script(script).await;

            assert_eq!(result, 1, "failed for {desc}");
            assert_eq!(calls, 5, "failed for {desc}");
            assert_eq!(
                elapsed,
                Duration::from_millis(10 + 20 + 40),
                "failed for {desc}",
            );
        }
    }

    #[tokio::test]
    async fn lookup_hostname() {
        let runtime = TokioRuntime::new(Handle::current());

        let dns = runtime
            .get_dns_resolver(ResolverOptions::default())
            .unwrap();
        let ips = dns.lookup_host_name("localhost").await.unwrap();
        assert!(
            !ips.is_empty(),
            "Expect localhost to resolve to more than 1 IPs."
        );
    }

    #[tokio::test]
    async fn default_resolver_txt_fails() {
        let default_resolver = TokioDefaultDnsResolver::new(ResolverOptions::default()).unwrap();

        let txt = default_resolver.lookup_txt("google.com").await;
        assert!(txt.is_err());
    }

    #[tokio::test]
    async fn default_resolver_custom_authority() {
        let opts = ResolverOptions::default().with_server_addr(Some("8.8.8.8:53".parse().unwrap()));
        let default_resolver = TokioDefaultDnsResolver::new(opts);
        assert!(default_resolver.is_err());
    }

    #[tokio::test(start_paused = true)]
    async fn now_reflects_paused_clock() {
        let runtime = TokioRuntime::new(Handle::current());
        let start = runtime.now();

        tokio::time::advance(Duration::from_secs(3600)).await;
        assert_eq!(runtime.now() - start, Duration::from_secs(3600));

        runtime.sleep(Duration::from_secs(60)).await;
        assert_eq!(runtime.now() - start, Duration::from_secs(3660));
    }

    /// Builds a multi-threaded Tokio runtime. Tests that use it run outside
    /// any Tokio runtime context themselves, as a non-Tokio caller would.
    fn multi_thread_runtime() -> tokio::runtime::Runtime {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
            .unwrap()
    }

    #[test]
    fn spawn_from_outside_runtime() {
        let rt = multi_thread_runtime();
        let runtime = TokioRuntime::new(rt.handle().clone());
        assert!(Handle::try_current().is_err());

        let (tx, rx) = mpsc::channel();
        runtime.spawn(Box::pin(async move {
            tx.send(()).unwrap();
        }));
        rx.recv_timeout(Duration::from_secs(5))
            .expect("spawned task did not run");
    }

    #[test]
    fn sleep_created_and_polled_outside_runtime() {
        let rt = multi_thread_runtime();
        let runtime = TokioRuntime::new(rt.handle().clone());

        // Both creating and polling the timer happen outside any Tokio
        // runtime context; the timer is driven by `rt`.
        let sleep = runtime.sleep(Duration::from_millis(10));
        futures_executor::block_on(sleep);
    }

    #[test]
    fn tcp_stream_polled_outside_runtime() {
        let rt = multi_thread_runtime();
        let runtime = TokioRuntime::new(rt.handle().clone());
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();

        let endpoint =
            futures_executor::block_on(runtime.tcp_stream(addr, TcpOptions::default())).unwrap();
        assert_eq!(
            endpoint.peer_address().downcast_ref::<TcpAddress>(),
            Some(&TcpAddress::new(addr))
        );
    }

    /// Verifies that a std TCP listener can be adopted and accepted on from a
    /// thread outside any Tokio runtime context, e.g. when an application
    /// creates its listeners before entering Tokio. Tokio would otherwise
    /// panic:
    /// - `TcpListener::from_std` panics when not called within a runtime
    ///   context, so `tcp_listener_from_std` must enter the runtime's handle;
    /// - `from_std` debug-asserts that the socket is non-blocking, so
    ///   `tcp_listener_from_std` must switch the (blocking) socket returned by
    ///   `std::net::TcpListener::bind` to non-blocking mode;
    /// - accepting panics when polled outside a runtime context, so `accept`
    ///   must run within the runtime's handle.
    #[test]
    fn tcp_listener_from_std_outside_runtime() {
        let rt = multi_thread_runtime();
        let runtime = TokioRuntime::new(rt.handle().clone());
        // A blocking socket, as returned by `bind`.
        let socket = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = socket.local_addr().unwrap();

        let listener = runtime.tcp_listener_from_std(socket).unwrap();
        let client = std::net::TcpStream::connect(addr).unwrap();
        let endpoint = futures_executor::block_on(listener.accept()).unwrap();
        assert_eq!(
            endpoint.peer_address().downcast_ref::<TcpAddress>(),
            Some(&TcpAddress::new(client.local_addr().unwrap()))
        );
    }

    /// Like [`tcp_listener_from_std_outside_runtime`], for Unix listeners:
    /// verifies that adopting a blocking std Unix listener and accepting on it
    /// outside any Tokio runtime context doesn't panic.
    #[cfg(unix)]
    #[test]
    fn unix_listener_from_std_outside_runtime() {
        use grpc::core::UnixAddress;

        let rt = multi_thread_runtime();
        let runtime = TokioRuntime::new(rt.handle().clone());
        let path = std::env::temp_dir().join(format!(
            "grpc-tokio-from-std-{}-{:?}.sock",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_file(&path);
        let socket = std::os::unix::net::UnixListener::bind(&path).unwrap();

        let listener = runtime.unix_listener_from_std(socket).unwrap();
        let _client = std::os::unix::net::UnixStream::connect(&path).unwrap();
        let endpoint = futures_executor::block_on(listener.accept()).unwrap();
        assert_eq!(
            endpoint
                .local_address()
                .downcast_ref::<UnixAddress>()
                .and_then(|addr| addr.as_pathname()),
            Some(path.as_path())
        );
        let _ = std::fs::remove_file(&path);
    }

    /// Verifies that adopting a socket that is not `SOCK_STREAM` fails, since
    /// `accept` on it would fail persistently with `EOPNOTSUPP`, which
    /// `accept_with_retry` retries immediately.
    #[cfg(unix)]
    #[test]
    fn tcp_listener_from_std_rejects_non_stream_socket() {
        let rt = multi_thread_runtime();
        let runtime = TokioRuntime::new(rt.handle().clone());
        let udp = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
        let socket = TcpListener::from(std::os::fd::OwnedFd::from(udp));

        let err = runtime.tcp_listener_from_std(socket).err().unwrap();
        assert!(err.contains("SOCK_STREAM"), "unexpected error: {err}");
    }

    #[test]
    fn dns_lookup_polled_outside_runtime() {
        let rt = multi_thread_runtime();
        let runtime = TokioRuntime::new(rt.handle().clone());

        let dns = runtime
            .get_dns_resolver(ResolverOptions::default())
            .unwrap();
        let ips = futures_executor::block_on(dns.lookup_host_name("localhost")).unwrap();
        assert!(!ips.is_empty());
    }
}
