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

use std::sync::Arc;

use crate::async_trait;
use crate::core::TcpAddress;
use crate::core::UnixAddress;
use crate::credentials::ChannelCredentials;
use crate::credentials::ProtocolInfo;
use crate::credentials::SecurityInfo;
use crate::credentials::SecurityLevel;
use crate::credentials::ServerCredentials;
use crate::credentials::call::CallCredentials;
use crate::credentials::client::ClientHandshakeInfo;
use crate::credentials::client::HandshakeOutput;
use crate::credentials::client::ValidateAuthority;
use crate::credentials::common::Authority;
use crate::credentials::server;
use crate::private;
use crate::rt::BoxEndpoint;
use crate::rt::GrpcEndpoint;
use crate::rt::GrpcRuntime;

pub const PROTOCOL_NAME: &str = "local";

/// An implementation of [`ChannelCredentials`] for connections on the same
/// machine.
///
/// This credential type does not perform any encryption or authentication. It
/// simply passes the raw underlying transport as the output.
#[derive(Debug, Clone, Default)]
pub struct LocalChannelCredentials {
    _private: (),
}

impl LocalChannelCredentials {
    /// Creates a new instance of `LocalChannelCredentials`.
    pub fn new() -> Self {
        Self { _private: () }
    }

    /// Creates a new ref-counted instance of `LocalChannelCredentials`.
    pub fn new_arc() -> Arc<Self> {
        Arc::new(Self { _private: () })
    }
}

/// An implementation of [`ValidateAuthority`] for local connections, allowing
/// any authority to be used.
#[derive(Debug, Clone)]
pub struct LocalConnectionAuthorityValidator;

impl ValidateAuthority for LocalConnectionAuthorityValidator {
    fn validate_authority(&self, _authority: &Authority) -> bool {
        true
    }
}

/// Which end of a connection is performing the handshake.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    Client,
    Server,
}

/// Returns the security level for a local connection, as seen from `side`.
/// It returns an error if a connection is not local.
/// Refer to L62: <https://github.com/grpc/proposal/blob/master/L62-core-call-credential-security-level.md>
fn security_level_for_endpoint(
    endpoint: &dyn GrpcEndpoint,
    side: Side,
) -> Result<SecurityLevel, String> {
    let peer_addr = endpoint.peer_address();
    // Traffic to a loopback peer address never leaves this host, so the peer
    // must be local.
    if let Some(tcp) = peer_addr.downcast_ref::<TcpAddress>()
        && tcp.socket_addr().ip().to_canonical().is_loopback()
    {
        return Ok(SecurityLevel::NoSecurity);
    }
    if peer_addr.downcast_ref::<UnixAddress>().is_some() {
        // Abstract Unix sockets are not protected by file system permissions.
        // The application is responsible for authorizing connections via
        // SO_PEERCRED.
        // TODO: Consider increasing the security level once gRPC supports
        // SO_PEERCRED.
        //
        // Only the listening socket's address determines who can connect: the
        // peer on the client, and the local address on the server.
        let listener_addr = match side {
            Side::Client => peer_addr,
            Side::Server => endpoint.local_address(),
        };
        if listener_addr
            .downcast_ref::<UnixAddress>()
            .is_some_and(|unix| unix.as_abstract_name().is_some())
        {
            return Ok(SecurityLevel::NoSecurity);
        }
        return Ok(SecurityLevel::PrivacyAndIntegrity);
    }
    Err(format!(
        "local credentials rejected connection to non-local address {}",
        peer_addr
    ))
}

#[async_trait]
impl ChannelCredentials for LocalChannelCredentials {
    async fn connect(
        &self,
        _authority: &Authority,
        source: BoxEndpoint,
        _info: &ClientHandshakeInfo,
        _runtime: &GrpcRuntime,
        _token: private::UnstableToken,
    ) -> Result<HandshakeOutput, String> {
        let security_level = security_level_for_endpoint(&*source, Side::Client)?;
        Ok(HandshakeOutput {
            endpoint: source,
            security_info: SecurityInfo::new(PROTOCOL_NAME)
                .with_security_level_and_scheme(security_level, "http"),
            authority_validator: Box::new(LocalConnectionAuthorityValidator),
        })
    }

    fn info(&self) -> &ProtocolInfo {
        static INFO: ProtocolInfo = ProtocolInfo::new(PROTOCOL_NAME);
        &INFO
    }

    fn get_call_credentials(&self, _: private::UnstableToken) -> Option<&Arc<dyn CallCredentials>> {
        None
    }
}

/// An implementation of [`ServerCredentials`] for local connections to pair
/// with a client using [`LocalChannelCredentials`].
#[derive(Debug, Clone, Default)]
pub struct LocalServerCredentials {
    _private: (),
}

impl LocalServerCredentials {
    /// Creates a new instance of the server credentials.
    pub fn new() -> Self {
        Self { _private: () }
    }
}

#[async_trait]
impl ServerCredentials for LocalServerCredentials {
    async fn accept(
        &self,
        source: BoxEndpoint,
        _runtime: GrpcRuntime,
        _token: private::UnstableToken,
    ) -> Result<server::HandshakeOutput, String> {
        let security_level = security_level_for_endpoint(&*source, Side::Server)?;
        Ok(server::HandshakeOutput {
            endpoint: source,
            security: SecurityInfo::new(PROTOCOL_NAME)
                .with_security_level_and_scheme(security_level, "http"),
        })
    }

    fn info(&self) -> &ProtocolInfo {
        static INFO: ProtocolInfo = ProtocolInfo::new(PROTOCOL_NAME);
        &INFO
    }
}

#[cfg(test)]
mod test {
    use tokio::io::AsyncReadExt;
    use tokio::io::AsyncWriteExt;
    use tokio::net::TcpListener;
    use tokio::net::TcpStream;

    use super::*;
    use crate::core::Address;
    use crate::core::ArcAddress;
    use crate::credentials::ChannelCredentials;
    use crate::credentials::SecurityLevel;
    use crate::credentials::ServerCredentials;
    use crate::credentials::client::ClientHandshakeInfo;
    use crate::credentials::common::Authority;
    use crate::rt;
    use crate::rt::EndpointIoStream;
    use crate::rt::StreamEndpoint;
    use crate::rt::TcpOptions;

    #[test]
    fn test_security_level_for_endpoint() {
        #[derive(Debug, PartialEq, Eq, Hash)]
        struct UnknownAddress;
        impl std::fmt::Display for UnknownAddress {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("unknown")
            }
        }
        impl Address for UnknownAddress {}

        fn tcp(addr: &str) -> ArcAddress {
            ArcAddress::new(TcpAddress::new(addr.parse().unwrap()))
        }
        fn unix_path(path: &str) -> ArcAddress {
            ArcAddress::new(UnixAddress::from_pathname(path).unwrap())
        }
        fn unix_abstract(name: &str) -> ArcAddress {
            ArcAddress::new(UnixAddress::from_abstract_name(name.as_bytes()))
        }
        fn unix_unnamed() -> ArcAddress {
            ArcAddress::new(UnixAddress::unnamed())
        }

        use Side::Client;
        use Side::Server;

        // Each case is a connection, as seen from one end: (description, side
        // performing the handshake, local address, peer address, expected level
        // or None for an error).
        let cases = [
            (
                "TCP IPv4 loopback, client side",
                Client,
                tcp("127.0.0.1:34567"),
                tcp("127.0.0.1:50051"),
                Some(SecurityLevel::NoSecurity),
            ),
            (
                "TCP IPv4 loopback, server side",
                Server,
                tcp("127.0.0.1:50051"),
                tcp("127.0.0.1:34567"),
                Some(SecurityLevel::NoSecurity),
            ),
            (
                "TCP IPv6 loopback",
                Server,
                tcp("[::1]:50051"),
                tcp("[::1]:34567"),
                Some(SecurityLevel::NoSecurity),
            ),
            // IPv4-mapped IPv6 loopback addresses are observed on dual-stack
            // (`[::]`) listeners.
            (
                "TCP IPv4-mapped IPv6 loopback",
                Server,
                tcp("[::ffff:127.0.0.1]:50051"),
                tcp("[::ffff:127.0.0.1]:34567"),
                Some(SecurityLevel::NoSecurity),
            ),
            (
                "TCP IPv4 non-loopback",
                Server,
                tcp("192.168.1.2:50051"),
                tcp("192.168.1.1:34567"),
                None,
            ),
            // Only the peer's address matters for TCP.
            (
                "TCP, client bound to loopback, to non-loopback, client side",
                Client,
                tcp("127.0.0.1:34567"),
                tcp("192.168.1.2:50051"),
                None,
            ),
            (
                "TCP, client bound to loopback, to non-loopback, server side",
                Server,
                tcp("192.168.1.2:50051"),
                tcp("127.0.0.1:34567"),
                Some(SecurityLevel::NoSecurity),
            ),
            (
                "TCP, client bound to non-loopback, to loopback, client side",
                Client,
                tcp("192.168.1.2:34567"),
                tcp("127.0.0.1:50051"),
                Some(SecurityLevel::NoSecurity),
            ),
            (
                "TCP, client bound to non-loopback, to loopback, server side",
                Server,
                tcp("127.0.0.1:50051"),
                tcp("192.168.1.2:34567"),
                None,
            ),
            (
                "TCP IPv6 non-loopback",
                Server,
                tcp("[2001:db8::2]:50051"),
                tcp("[2001:db8::1]:34567"),
                None,
            ),
            (
                "TCP IPv4-mapped IPv6 non-loopback",
                Server,
                tcp("[::ffff:192.168.1.2]:50051"),
                tcp("[::ffff:192.168.1.1]:34567"),
                None,
            ),
            (
                "Unix pathname, client side",
                Client,
                unix_unnamed(),
                unix_path("/file/path/name.sock"),
                Some(SecurityLevel::PrivacyAndIntegrity),
            ),
            (
                "Unix pathname, server side",
                Server,
                unix_path("/file/path/name.sock"),
                unix_unnamed(),
                Some(SecurityLevel::PrivacyAndIntegrity),
            ),
            // Abstract sockets are not protected by file system permissions.
            (
                "Unix abstract, client side",
                Client,
                unix_unnamed(),
                unix_abstract("abstract-sock"),
                Some(SecurityLevel::NoSecurity),
            ),
            (
                "Unix abstract, server side",
                Server,
                unix_abstract("abstract-sock"),
                unix_unnamed(),
                Some(SecurityLevel::NoSecurity),
            ),
            (
                "Unix abstract, client side, client bound to a pathname",
                Client,
                unix_path("/file/path/client.sock"),
                unix_abstract("abstract-sock"),
                Some(SecurityLevel::NoSecurity),
            ),
            (
                "Unix abstract, server side, client bound to a pathname",
                Server,
                unix_abstract("abstract-sock"),
                unix_path("/file/path/client.sock"),
                Some(SecurityLevel::NoSecurity),
            ),
            // Linux automatically binds a client to an abstract name if it sets
            // SO_PASSCRED; the pathname listener is still protected.
            (
                "Unix pathname, client side, client autobound to an abstract name",
                Client,
                unix_abstract("00001"),
                unix_path("/file/path/name.sock"),
                Some(SecurityLevel::PrivacyAndIntegrity),
            ),
            (
                "Unix pathname, server side, client autobound to an abstract name",
                Server,
                unix_path("/file/path/name.sock"),
                unix_abstract("00001"),
                Some(SecurityLevel::PrivacyAndIntegrity),
            ),
            // E.g. a socketpair or an inherited file descriptor.
            (
                "Unix unnamed on both ends, client side",
                Client,
                unix_unnamed(),
                unix_unnamed(),
                Some(SecurityLevel::PrivacyAndIntegrity),
            ),
            (
                "Unix unnamed on both ends, server side",
                Server,
                unix_unnamed(),
                unix_unnamed(),
                Some(SecurityLevel::PrivacyAndIntegrity),
            ),
            (
                "unknown address type",
                Client,
                ArcAddress::new(UnknownAddress),
                ArcAddress::new(UnknownAddress),
                None,
            ),
        ];

        for (desc, side, local, peer, want) in cases {
            let endpoint = StreamEndpoint::new(tokio::io::duplex(1).0, local, peer);
            let got = security_level_for_endpoint(&endpoint, side);
            match want {
                Some(want) => assert_eq!(got, Ok(want), "{desc}"),
                None => assert!(got.is_err(), "{desc}: got {got:?}, want an error"),
            }
        }
    }

    #[tokio::test]
    async fn test_local_client_credentials() {
        let creds = LocalChannelCredentials::new();

        let info = creds.info();
        assert_eq!(info.security_protocol(), "local");

        let addr = "127.0.0.1:0";
        let listener = TcpListener::bind(addr).await.unwrap();
        let server_addr = listener.local_addr().unwrap();
        let authority = Authority::new("localhost".to_string(), Some(server_addr.port()));

        let runtime = rt::test_runtime();
        let endpoint = runtime
            .tcp_stream(server_addr, TcpOptions::default())
            .await
            .unwrap();
        let handshake_info = ClientHandshakeInfo::default();

        let output = creds
            .connect(
                &authority,
                endpoint,
                &handshake_info,
                &runtime,
                private::UnstableToken,
            )
            .await
            .unwrap();

        let endpoint = output.endpoint;
        let security_info = output.security_info;
        let authority_validator = output.authority_validator;

        // Verify security info and scheme.
        assert_eq!(security_info.security_protocol(), "local");
        assert_eq!(security_info.security_level(), SecurityLevel::NoSecurity);
        assert_eq!(security_info.scheme(), "http");

        // Verify data transfer.
        let (mut server_stream, _) = listener.accept().await.unwrap();
        assert_eq!(
            endpoint.local_address().downcast_ref::<TcpAddress>(),
            Some(&TcpAddress::new(server_stream.peer_addr().unwrap()))
        );
        let test_data = b"hello grpc";
        server_stream.write_all(test_data).await.unwrap();

        let mut buf = vec![0u8; test_data.len()];
        EndpointIoStream::new(endpoint)
            .read_exact(&mut buf)
            .await
            .unwrap();
        assert_eq!(buf, test_data);

        // Validate arbitrary authority.
        assert!(authority_validator.validate_authority(&authority));
    }

    #[tokio::test]
    async fn test_local_server_credentials() {
        let creds = LocalServerCredentials::new();

        let info = creds.info();
        assert_eq!(info.security_protocol, "local");

        let addr = "127.0.0.1:0";
        let runtime = rt::test_runtime();
        let listener = TcpListener::bind(addr).await.unwrap();
        let server_addr = listener.local_addr().unwrap();

        let client_handle = tokio::spawn(async move {
            let mut stream = TcpStream::connect(server_addr).await.unwrap();
            let data = b"hello grpc";
            stream.write_all(data).await.unwrap();

            // Keep the connection alive for a bit so server can read.
            let mut buf = vec![0u8; 1];
            let _ = stream.read(&mut buf).await;
        });

        let (stream, _) = listener.accept().await.unwrap();
        let server_stream = StreamEndpoint::new_from_tcp(stream).unwrap();

        let output = creds
            .accept(Box::new(server_stream), runtime, private::UnstableToken)
            .await
            .unwrap();
        let endpoint = output.endpoint;
        let security_info = output.security;

        assert_eq!(security_info.security_protocol(), "local");
        assert_eq!(security_info.security_level(), SecurityLevel::NoSecurity);
        assert_eq!(security_info.scheme(), "http");

        let mut buf = vec![0u8; 10];
        EndpointIoStream::new(endpoint)
            .read_exact(&mut buf)
            .await
            .unwrap();
        assert_eq!(&buf[..], b"hello grpc");

        client_handle.abort();
    }

    #[tokio::test]
    async fn test_dyn_server_credential_dispatch() {
        let creds = LocalServerCredentials::new();
        let dyn_creds: Arc<dyn ServerCredentials> = Arc::new(creds);

        let info = dyn_creds.info();
        assert_eq!(info.security_protocol, "local");

        let addr = "127.0.0.1:0";
        let runtime = rt::test_runtime();
        let listener = TcpListener::bind(addr).await.unwrap();
        let server_addr = listener.local_addr().unwrap();

        let client_handle = tokio::spawn(async move {
            let mut stream = TcpStream::connect(server_addr).await.unwrap();
            let data = b"hello dynamic grpc server";
            stream.write_all(data).await.unwrap();

            // Keep the connection alive for a bit so server can read
            let mut buf = vec![0u8; 1];
            let _ = stream.read(&mut buf).await;
        });

        let (stream, _) = listener.accept().await.unwrap();
        let server_stream = StreamEndpoint::new_from_tcp(stream).unwrap();

        let result = dyn_creds
            .accept(
                Box::new(server_stream) as BoxEndpoint,
                runtime,
                private::UnstableToken,
            )
            .await;

        assert!(result.is_ok());
        let output = result.unwrap();
        let endpoint = output.endpoint;
        let security_info = output.security;

        assert_eq!(security_info.security_protocol(), "local");
        assert_eq!(security_info.security_level(), SecurityLevel::NoSecurity);
        assert_eq!(security_info.scheme(), "http");

        let mut buf = vec![0u8; 25];
        EndpointIoStream::new(endpoint)
            .read_exact(&mut buf)
            .await
            .unwrap();
        assert_eq!(&buf[..], b"hello dynamic grpc server");

        client_handle.abort();
    }

    // Both ends of a real connection over an abstract Unix socket report
    // NoSecurity, including the server, whose peer (the client) is unnamed.
    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn test_local_credentials_abstract_unix_socket() {
        use std::os::linux::net::SocketAddrExt;
        use std::os::unix::net::SocketAddr;
        use std::os::unix::net::UnixListener;

        use crate::rt::UnixSocketOptions;

        // Abstract names are shared by all processes in a network namespace.
        let name = format!(
            "grpc-local-creds-test-{}-{}",
            std::process::id(),
            rand::random::<u64>()
        );
        let addr = SocketAddr::from_abstract_name(name.as_bytes()).unwrap();
        let listener = UnixListener::bind_addr(&addr).unwrap();
        let runtime = rt::test_runtime();
        let listener = runtime.unix_listener_from_std(listener).unwrap();

        // Establish the connection.
        let path = UnixAddress::from_abstract_name(name.as_bytes())
            .to_path_buf()
            .unwrap();
        let client_endpoint = runtime
            .unix_stream(path, UnixSocketOptions::default())
            .await
            .unwrap();
        let server_endpoint = listener.accept().await.unwrap();
        assert!(
            server_endpoint
                .peer_address()
                .downcast_ref::<UnixAddress>()
                .is_some_and(|a| a.is_unnamed())
        );

        // Client handshake.
        let client_output = LocalChannelCredentials::new()
            .connect(
                &Authority::new("localhost".to_string(), None),
                client_endpoint,
                &ClientHandshakeInfo::default(),
                &runtime,
                private::UnstableToken,
            )
            .await
            .unwrap();
        assert_eq!(
            client_output.security_info.security_level(),
            SecurityLevel::NoSecurity
        );

        // Server handshake.
        let server_output = LocalServerCredentials::new()
            .accept(server_endpoint, runtime, private::UnstableToken)
            .await
            .unwrap();
        assert_eq!(
            server_output.security.security_level(),
            SecurityLevel::NoSecurity
        );
    }
}
