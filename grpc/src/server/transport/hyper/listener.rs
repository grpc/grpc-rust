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

use std::net::TcpListener;
#[cfg(unix)]
use std::os::unix::net::UnixListener;
use std::sync::Arc;

use super::connection::Http2Transport;
use crate::credentials::ServerCredentials;
use crate::private::SealedToken;
use crate::rt::EndpointListener;
use crate::rt::GrpcRuntime;
use crate::server::Listener;
use crate::server::ListenerAddress;
use crate::server::http2_config::Http2Config;

/// A gRPC [`Listener`] that accepts HTTP/2 connections on a socket.
///
/// The socket is bound and configured by the caller, e.g. with
/// [`TcpListener::bind`] or with a crate like `socket2` to set
/// options such as `SO_REUSEPORT`. Pass it to [`Http2Listener::tcp`] or
/// [`Http2Listener::unix`], optionally configure the listener, then call
/// [`Http2ListenerBuilder::build`]:
///
/// ```ignore
/// let socket = TcpListener::bind(addr)?;
/// let listener = Http2Listener::tcp(socket, creds, runtime)
///     .with_config(config)
///     .build()?;
/// ```
///
/// Each listener has its own server credentials, [`Http2Config`], and
/// [`GrpcRuntime`], so a server can, for example, serve local and public ports
/// with different settings.
pub struct Http2Listener {
    listener: Box<dyn EndpointListener>,
    creds: Arc<dyn ServerCredentials>,
    config: Arc<Http2Config>,
    runtime: GrpcRuntime,
}

impl Http2Listener {
    /// Wraps an [`EndpointListener`] already adopted by `runtime`.
    pub(crate) fn new(
        listener: Box<dyn EndpointListener>,
        creds: Arc<dyn ServerCredentials>,
        config: Http2Config,
        runtime: GrpcRuntime,
    ) -> Self {
        Self {
            listener,
            creds,
            config: Arc::new(config),
            runtime,
        }
    }

    /// Returns a builder for an HTTP/2 listener on a bound TCP socket.
    ///
    /// `creds` specifies the server-side credentials (e.g. TLS certificates)
    /// used for every connection accepted by this listener. `runtime` is used
    /// to accept and drive connections. `socket` may be in blocking or
    /// non-blocking mode.
    pub fn tcp(
        socket: TcpListener,
        creds: Arc<dyn ServerCredentials>,
        runtime: GrpcRuntime,
    ) -> Http2ListenerBuilder {
        Http2ListenerBuilder::new(Socket::Tcp(socket), creds, runtime)
    }

    /// Returns a builder for an HTTP/2 listener on a bound Unix socket.
    ///
    /// `creds` specifies the server-side credentials used for every connection
    /// accepted by this listener. `runtime` is used to accept and drive
    /// connections. `socket` may be in blocking or non-blocking mode.
    #[cfg(unix)]
    pub fn unix(
        socket: UnixListener,
        creds: Arc<dyn ServerCredentials>,
        runtime: GrpcRuntime,
    ) -> Http2ListenerBuilder {
        Http2ListenerBuilder::new(Socket::Unix(socket), creds, runtime)
    }
}

/// The bound socket an [`Http2ListenerBuilder`] accepts connections on.
enum Socket {
    Tcp(TcpListener),
    #[cfg(unix)]
    Unix(UnixListener),
}

/// Configures an [`Http2Listener`] before creating it.
///
/// Created by [`Http2Listener::tcp`] or [`Http2Listener::unix`].
#[must_use = "call `build` to create the listener"]
pub struct Http2ListenerBuilder {
    socket: Socket,
    creds: Arc<dyn ServerCredentials>,
    config: Http2Config,
    runtime: GrpcRuntime,
}

impl Http2ListenerBuilder {
    fn new(socket: Socket, creds: Arc<dyn ServerCredentials>, runtime: GrpcRuntime) -> Self {
        Self {
            socket,
            creds,
            config: Http2Config::default(),
            runtime,
        }
    }

    /// Sets the HTTP/2 configuration for connections accepted by the listener.
    pub fn with_config(mut self, config: Http2Config) -> Self {
        self.config = config;
        self
    }

    /// Creates the listener, registering the socket with the runtime.
    ///
    /// # Errors
    ///
    /// Returns an error if the runtime can't adopt the socket, e.g. because it
    /// doesn't support Unix sockets.
    pub fn build(self) -> Result<Http2Listener, String> {
        let listener = match self.socket {
            Socket::Tcp(socket) => self.runtime.tcp_listener_from_std(socket)?,
            #[cfg(unix)]
            Socket::Unix(socket) => self.runtime.unix_listener_from_std(socket)?,
        };
        Ok(Http2Listener::new(
            listener,
            self.creds,
            self.config,
            self.runtime,
        ))
    }
}

impl Listener for Http2Listener {
    type Transport = Http2Transport;

    async fn accept(&self, _token: SealedToken) -> Result<Self::Transport, String> {
        self.listener.accept().await.map(|endpoint| {
            Http2Transport::new(
                endpoint,
                self.creds.clone(),
                self.config.clone(),
                self.runtime.clone(),
            )
        })
    }

    fn runtime(&self, _token: SealedToken) -> &GrpcRuntime {
        &self.runtime
    }

    fn local_addr(&self) -> &dyn ListenerAddress {
        self.listener.local_addr()
    }
}

#[cfg(test)]
mod tests {
    use std::any::Any;
    use std::net::IpAddr;
    use std::net::Ipv4Addr;
    use std::net::SocketAddr;
    use std::net::TcpListener;
    use std::os::unix::net::UnixListener;
    use std::sync::Arc;

    use super::Http2Listener;
    use crate::async_trait;
    use crate::credentials::LocalServerCredentials;
    use crate::private::SealedToken;
    use crate::rt::BoxEndpoint;
    use crate::rt::EndpointListener;
    use crate::rt::TcpOptions;
    use crate::rt::test_runtime;
    use crate::server::Listener;
    use crate::server::ListenerAddress;
    use crate::server::TcpAddress;
    use crate::server::http2_config::Http2Config;

    const FAKE_ACCEPT_ERROR: &str = "fake accept error";
    const FAKE_LOCAL_ADDR: SocketAddr =
        SocketAddr::new(IpAddr::V4(Ipv4Addr::new(192, 0, 2, 1)), 50051);

    /// An [`EndpointListener`] whose `accept` always fails and whose
    /// `local_addr` is a fixed TEST-NET-1 address.
    struct FakeEndpointListener;

    #[async_trait]
    impl EndpointListener for FakeEndpointListener {
        async fn accept(&self) -> Result<BoxEndpoint, String> {
            Err(FAKE_ACCEPT_ERROR.to_string())
        }

        fn local_addr(&self) -> &dyn ListenerAddress {
            &TcpAddress(FAKE_LOCAL_ADDR)
        }
    }

    fn fake_listener() -> Http2Listener {
        Http2Listener::new(
            Box::new(FakeEndpointListener),
            Arc::new(LocalServerCredentials::new()),
            Http2Config::default(),
            test_runtime(),
        )
    }

    fn local_creds() -> Arc<LocalServerCredentials> {
        Arc::new(LocalServerCredentials::new())
    }

    /// Returns the TCP address `listener` is bound to.
    fn tcp_addr(listener: &Http2Listener) -> SocketAddr {
        (listener.local_addr() as &dyn Any)
            .downcast_ref::<TcpAddress>()
            .expect("expected a TcpAddress")
            .0
    }

    // `TcpListener::bind` returns a socket in blocking mode, so this
    // also verifies that `build` switches it to non-blocking mode.
    #[tokio::test]
    async fn tcp_accepts_connection_on_blocking_socket() {
        let rt = test_runtime();
        let socket = TcpListener::bind("127.0.0.1:0").unwrap();
        let bound_addr = socket.local_addr().unwrap();
        let listener = Http2Listener::tcp(socket, local_creds(), rt.clone())
            .build()
            .unwrap();
        let addr = tcp_addr(&listener);
        assert_eq!(addr, bound_addr);
        let _client = rt.tcp_stream(addr, TcpOptions::default()).await.unwrap();

        let _transport = listener.accept(SealedToken).await.expect("accept failed");
    }

    #[tokio::test]
    async fn tcp_accepts_connection_on_nonblocking_socket() {
        let rt = test_runtime();
        let socket = TcpListener::bind("127.0.0.1:0").unwrap();
        socket.set_nonblocking(true).unwrap();
        let listener = Http2Listener::tcp(socket, local_creds(), rt.clone())
            .build()
            .unwrap();
        let _client = rt
            .tcp_stream(tcp_addr(&listener), TcpOptions::default())
            .await
            .unwrap();

        let _transport = listener.accept(SealedToken).await.expect("accept failed");
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn unix_accepts_connection() {
        use crate::rt::UnixSocketOptions;

        let rt = test_runtime();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("hyper.sock");
        let socket = UnixListener::bind(&path).unwrap();
        let listener = Http2Listener::unix(socket, local_creds(), rt.clone())
            .build()
            .unwrap();
        let _client = rt
            .unix_stream(path, UnixSocketOptions::default())
            .await
            .unwrap();

        let _transport = listener.accept(SealedToken).await.expect("accept failed");
    }

    #[tokio::test]
    async fn accept_returns_endpoint_listener_error() {
        let listener = fake_listener();

        let err = listener.accept(SealedToken).await.err();

        assert_eq!(err.as_deref(), Some(FAKE_ACCEPT_ERROR));
    }

    #[test]
    fn local_addr_returns_endpoint_listener_address() {
        let listener = fake_listener();

        let local_addr = listener.local_addr();

        let addr = (local_addr as &dyn Any).downcast_ref::<TcpAddress>();
        assert_eq!(addr, Some(&TcpAddress(FAKE_LOCAL_ADDR)));
    }

    #[tokio::test]
    async fn builder_uses_default_config() {
        let socket = TcpListener::bind("127.0.0.1:0").unwrap();
        let listener = Http2Listener::tcp(socket, local_creds(), test_runtime())
            .build()
            .unwrap();

        assert_eq!(listener.config.get_max_recv_message_size(), None);
    }

    #[tokio::test]
    async fn build_applies_config() {
        let socket = TcpListener::bind("127.0.0.1:0").unwrap();
        let listener = Http2Listener::tcp(socket, local_creds(), test_runtime())
            .with_config(Http2Config::new().with_max_recv_message_size(1024))
            .build()
            .unwrap();

        assert_eq!(listener.config.get_max_recv_message_size(), Some(1024));
    }
}
