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

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;

use crate::credentials::ServerCredentials;
use crate::private::SealedToken;
use crate::rt::EndpointListener;
use crate::rt::GrpcRuntime;
use crate::rt::UnixSocketOptions;
use crate::server::Listener;
use crate::server::ListenerAddress;
use crate::server::http2_config::Http2Config;

use super::connection::Http2Transport;

/// A gRPC [`Listener`] that accepts HTTP/2 connections on a socket.
///
/// Create one with [`Http2Listener::tcp`] or [`Http2Listener::unix`], optionally
/// configure it, then call [`Http2ListenerBuilder::bind`]:
///
/// ```ignore
/// let listener = Http2Listener::tcp(addr, creds, runtime)
///     .with_config(config)
///     .bind()
///     .await?;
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
    /// Wraps an already-bound [`EndpointListener`].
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

    /// Returns a builder for an HTTP/2 listener on a TCP address.
    ///
    /// `creds` specifies the server-side credentials (e.g. TLS certificates)
    /// used for every connection accepted by this listener. `runtime` is used
    /// to bind the socket and to drive accepted connections.
    pub fn tcp(
        addr: SocketAddr,
        creds: Arc<dyn ServerCredentials>,
        runtime: GrpcRuntime,
    ) -> Http2ListenerBuilder {
        Http2ListenerBuilder::new(SocketTarget::Tcp(addr), creds, runtime)
    }

    /// Returns a builder for an HTTP/2 listener on a Unix socket path.
    ///
    /// `creds` specifies the server-side credentials used for every connection
    /// accepted by this listener. `runtime` is used to bind the socket and to
    /// drive accepted connections. With the Tokio runtime on Linux, paths
    /// starting with `\0` are treated as abstract namespace sockets.
    pub fn unix(
        path: PathBuf,
        creds: Arc<dyn ServerCredentials>,
        runtime: GrpcRuntime,
    ) -> Http2ListenerBuilder {
        Http2ListenerBuilder::new(SocketTarget::Unix(path), creds, runtime)
    }
}

/// The socket an [`Http2ListenerBuilder`] binds to.
enum SocketTarget {
    Tcp(SocketAddr),
    Unix(PathBuf),
}

/// Configures an [`Http2Listener`] before binding it.
///
/// Created by [`Http2Listener::tcp`] or [`Http2Listener::unix`].
#[must_use = "call `bind` to create the listener"]
pub struct Http2ListenerBuilder {
    target: SocketTarget,
    creds: Arc<dyn ServerCredentials>,
    config: Http2Config,
    runtime: GrpcRuntime,
}

impl Http2ListenerBuilder {
    fn new(target: SocketTarget, creds: Arc<dyn ServerCredentials>, runtime: GrpcRuntime) -> Self {
        Self {
            target,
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

    /// Binds the socket and returns the listener.
    ///
    /// # Errors
    ///
    /// Returns an error if the runtime fails to bind the address or path, or
    /// (for Unix sockets) does not support Unix sockets on this platform.
    pub async fn bind(self) -> Result<Http2Listener, String> {
        let listener = match self.target {
            SocketTarget::Tcp(addr) => self.runtime.tcp_listener(addr).await?,
            SocketTarget::Unix(path) => {
                self.runtime
                    .unix_listener(path, UnixSocketOptions::default())
                    .await?
            }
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
    use std::sync::Arc;

    use tempfile::tempdir;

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

    #[tokio::test]
    async fn tcp_accepts_connection() {
        let rt = test_runtime();
        let listener = Http2Listener::tcp(
            "127.0.0.1:0".parse().unwrap(),
            Arc::new(LocalServerCredentials::new()),
            rt.clone(),
        )
        .bind()
        .await
        .unwrap();
        let local_addr = listener.local_addr();
        let addr = (local_addr as &dyn Any)
            .downcast_ref::<TcpAddress>()
            .unwrap()
            .0;
        let _client = rt.tcp_stream(addr, TcpOptions::default()).await.unwrap();

        let _transport = listener.accept(SealedToken).await.expect("accept failed");
    }

    #[tokio::test]
    async fn tcp_returns_error_when_address_in_use() {
        let rt = test_runtime();
        let occupied = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = occupied.local_addr().unwrap();

        let result = Http2Listener::tcp(addr, Arc::new(LocalServerCredentials::new()), rt)
            .bind()
            .await;

        assert!(result.is_err());
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn unix_accepts_connection() {
        use crate::rt::UnixSocketOptions;

        let rt = test_runtime();
        let dir = tempdir().unwrap();
        let path = dir.path().join("hyper.sock");
        let listener = Http2Listener::unix(
            path.clone(),
            Arc::new(LocalServerCredentials::new()),
            rt.clone(),
        )
        .bind()
        .await
        .unwrap();
        let _client = rt
            .unix_stream(path, UnixSocketOptions::default())
            .await
            .unwrap();

        let _transport = listener.accept(SealedToken).await.expect("accept failed");
    }

    #[tokio::test]
    async fn unix_returns_error_when_bind_fails() {
        let rt = test_runtime();
        let dir = tempdir().unwrap();
        let path = dir.path().join("missing").join("hyper.sock");

        let result = Http2Listener::unix(path, Arc::new(LocalServerCredentials::new()), rt)
            .bind()
            .await;

        assert!(result.is_err());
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

    #[test]
    fn builder_uses_default_config() {
        let builder = Http2Listener::tcp(
            "127.0.0.1:0".parse().unwrap(),
            Arc::new(LocalServerCredentials::new()),
            test_runtime(),
        );

        assert_eq!(builder.config.get_max_recv_message_size(), None);
    }

    #[tokio::test]
    async fn bind_applies_config() {
        let listener = Http2Listener::tcp(
            "127.0.0.1:0".parse().unwrap(),
            Arc::new(LocalServerCredentials::new()),
            test_runtime(),
        )
        .with_config(Http2Config::new().with_max_recv_message_size(1024))
        .bind()
        .await
        .unwrap();

        assert_eq!(listener.config.get_max_recv_message_size(), Some(1024));
    }
}
