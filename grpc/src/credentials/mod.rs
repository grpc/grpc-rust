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

//! Authentication and security credentials (e.g. TLS and OAuth2).
//!
//! This module provides traits and types for handling credentials in gRPC,
//! including channel credentials (for securing connections) and call
//! credentials (for authenticating individual RPCs).
//!
//! # Key Concepts
//!
//! - **[`ChannelCredentials`]:** Trait for client-side transport security
//!   (e.g., TLS). May also include [`CallCredentials`] by using
//!   [`CompositeChannelCredentials`].
//! - **[`ServerCredentials`]:** Trait for server-side transport security.

pub mod call;
pub(crate) mod client;
mod local;
pub(crate) mod server;

use std::sync::Arc;

use crate::async_trait;
pub use client::CompositeChannelCredentials;
pub use local::LocalChannelCredentials;
pub use local::LocalServerCredentials;

use crate::attributes::Attributes;
use crate::credentials::call::CallCredentials;
use crate::credentials::client::ClientHandshakeInfo;
use crate::credentials::client::HandshakeOutput;
use crate::credentials::common::Authority;
use crate::private;
use crate::rt::BoxEndpoint;
use crate::rt::GrpcRuntime;

/// Client-side trait for all live gRPC wire protocols and supported transport
/// security protocols (e.g., TLS, ALTS).
///
/// Also includes the ability to attach [`CallCredentials`] when used with the
/// [`CompositeChannelCredentials`].
#[async_trait]
pub trait ChannelCredentials: Send + Sync + 'static {
    /// Provides the ProtocolInfo of these credentials.
    fn info(&self) -> &ProtocolInfo;

    /// Returns call credentials to be used for all RPCs made on a connection.
    #[doc(hidden)]
    fn get_call_credentials(
        &self,
        token: private::UnstableToken,
    ) -> Option<&Arc<dyn CallCredentials>>;

    /// Performs the client-side authentication handshake on a raw endpoint.
    ///
    /// This method wraps the provided `source` endpoint with the security protocol
    /// (e.g., TLS) and returns the authenticated endpoint along with its
    /// security details.
    ///
    /// # Arguments
    ///
    /// * `authority` - The `:authority` header value to be used when creating
    ///   new streams.
    ///   **Important:** Implementations must use this value as the server name
    ///   (e.g., for SNI) during the handshake.
    /// * `source` - The raw connection handle.
    /// * `info` - Additional context passed from the resolver or load balancer.
    #[doc(hidden)]
    async fn connect(
        &self,
        authority: &Authority,
        source: BoxEndpoint,
        info: &ClientHandshakeInfo,
        runtime: &GrpcRuntime,
        token: private::UnstableToken,
    ) -> Result<HandshakeOutput, String>;
}

/// Server-side trait for all live gRPC wire protocols and supported
/// transport security protocols (e.g., TLS, ALTS).
#[async_trait]
pub trait ServerCredentials: Send + Sync + 'static {
    /// Provides the ProtocolInfo of these credentials.
    fn info(&self) -> &ProtocolInfo;

    /// Performs the server-side authentication handshake.
    ///
    /// This method wraps the incoming raw `source` connection with the configured
    /// security protocol (e.g., TLS).
    #[doc(hidden)]
    async fn accept(
        &self,
        source: BoxEndpoint,
        runtime: GrpcRuntime,
        token: private::UnstableToken,
    ) -> Result<server::HandshakeOutput, String>;
}

/// Defines the level of protection provided by an established connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[non_exhaustive]
pub enum SecurityLevel {
    /// The connection is insecure; no protection is applied.
    NoSecurity,
    /// The connection guarantees data integrity (tamper-proofing) but not
    /// privacy.
    ///
    /// Payloads are visible to observers but cannot be modified without
    /// detection.
    IntegrityOnly,
    /// The connection guarantees both privacy (confidentiality) and data
    /// integrity.
    ///
    /// This is the standard level for secure transports like TLS.
    PrivacyAndIntegrity,
}

/// Represents the security state of an established connection.
#[derive(Debug, Clone)]
pub struct SecurityInfo {
    security_protocol: &'static str,
    security_level: SecurityLevel,
    scheme: &'static str,
    /// Stores extra data derived from the underlying protocol.
    attributes: Attributes,
}

impl SecurityInfo {
    /// Creates a new `SecurityInfo` for the security protocol given, with
    /// [`SecurityLevel::NoSecurity`] and the `"http"` URI `:scheme`.
    pub fn new(security_protocol: &'static str) -> Self {
        Self {
            security_protocol,
            security_level: SecurityLevel::NoSecurity,
            scheme: "http",
            attributes: Attributes::new(),
        }
    }

    /// Sets the security level and URI `:scheme` (e.g., `"http"` or `"https"`)
    /// of this `SecurityInfo`.
    pub fn with_security_level_and_scheme(
        mut self,
        security_level: SecurityLevel,
        scheme: &'static str,
    ) -> Self {
        self.security_level = security_level;
        self.scheme = scheme;
        self
    }

    /// Returns the security protocol of this `SecurityInfo`.
    pub fn security_protocol(&self) -> &'static str {
        self.security_protocol
    }

    /// Returns the security level of this `SecurityInfo`.
    pub fn security_level(&self) -> SecurityLevel {
        self.security_level
    }

    /// Returns the URI `:scheme` of this `SecurityInfo` (e.g., `"http"` or
    /// `"https"`).
    pub fn scheme(&self) -> &'static str {
        self.scheme
    }

    /// Returns the attributes of this `SecurityInfo`.
    pub fn attributes(&self) -> &Attributes {
        &self.attributes
    }

    /// Returns the mutable attributes of this `SecurityInfo`.
    pub fn attributes_mut(&mut self) -> &mut Attributes {
        &mut self.attributes
    }
}

pub(crate) mod common {
    /// Represents the value passed as the `:authority` pseudo-header, typically
    /// in the form `host:port`.
    ///
    /// IPv6 literals in `host` are stored without enclosing `[]` (e.g. `"::1"`).
    #[derive(Clone, PartialEq, Debug)]
    pub struct Authority {
        host: String,
        port: Option<u16>,
    }

    impl Authority {
        pub fn new(host: impl Into<String>, port: Option<u16>) -> Self {
            Self {
                host: host.into(),
                port,
            }
        }

        /// Parses an authority string into a host and optional port.
        ///
        /// Handles bracketed IP literals with or without a port (e.g., `"[::1]"`
        /// and `"[::1]:80"`), stripping the surrounding `[]` from `host`, as
        /// well as unbracketed `host:port` pairs (e.g., `"localhost:8080"`). An
        /// empty port after a trailing colon (e.g., `"grpc.io:"` or `"[::1]:"`)
        /// will have `None` port, per RFC 3986.
        ///
        /// When the input cannot be parsed, the entire input is returned as
        /// the host with `port` set to `None`. Such inputs have no semantics, so
        /// calling [`Self::host_port_string()`] will have an arbitrary result.
        pub(crate) fn from_host_port_str(host_and_port: &str) -> Self {
            if let Some(rest) = host_and_port.strip_prefix('[') {
                // Bracketed IP-literal (e.g., "[::1]" or "[::1]:80").
                // RFC 3986 only permits IPv6/IPvFuture literals inside brackets
                // (never hostnames or IPv4), so require ':' and no nested '['.
                if let Some((host, after_bracket)) = rest.split_once(']')
                    && host.contains(':')
                    && !host.contains('[')
                {
                    if after_bracket.is_empty() {
                        return Self::new(host, None);
                    }
                    if let Some(port_str) = after_bracket.strip_prefix(':')
                        && let Ok(port) = parse_optional_port(port_str)
                    {
                        return Self::new(host, port);
                    }
                }
                return Self::new(host_and_port, None);
            }

            // Unbracketed host[:port] (IPv4 or hostname, e.g., "localhost:8080").
            // Multiple colons indicate a bare IPv6 literal (or invalid input)
            // without an unambiguous port delimiter.
            if let Some((host, port_str)) = host_and_port.split_once(':')
                && !host.contains(['[', ']'])
                && !port_str.contains(':')
                && let Ok(port) = parse_optional_port(port_str)
            {
                return Self::new(host, port);
            }

            Self::new(host_and_port, None)
        }

        pub fn host(&self) -> &str {
            &self.host
        }

        pub fn port(&self) -> Option<u16> {
            self.port
        }

        pub fn set_port(&mut self, port: Option<u16>) {
            self.port = port;
        }

        /// Format an authority string from the host and port. If the host is
        /// invalid, then the result is arbitrary.
        pub fn host_port_string(&self) -> String {
            match (self.host.contains(':'), self.port) {
                (true, None) => format!("[{}]", self.host),
                (true, Some(port)) => format!("[{}]:{port}", self.host),
                (false, None) => self.host.clone(),
                (false, Some(port)) => format!("{}:{port}", self.host),
            }
        }
    }

    /// Parses an RFC 3986 port (`*DIGIT`). Returns `Ok(None)` for an empty
    /// port, `Ok(Some(port))` for a valid numeric port, and `Err(())`
    /// otherwise.
    fn parse_optional_port(port_str: &str) -> Result<Option<u16>, ()> {
        if port_str.is_empty() {
            return Ok(None);
        }
        // Reject non-digits (e.g. leading '+') that `u16::from_str` accepts.
        if !port_str.bytes().all(|b| b.is_ascii_digit()) {
            return Err(());
        }
        port_str.parse::<u16>().map(Some).map_err(|_| ())
    }
}

/// Contains information about a [`ChannelCredentials`] or
/// [`ServerCredentials`].
#[derive(Debug)]
pub struct ProtocolInfo {
    security_protocol: &'static str,
}

impl ProtocolInfo {
    pub(crate) const fn new(security_protocol: &'static str) -> Self {
        Self { security_protocol }
    }

    /// Returns the security protocol name currently in use, e.g. "tls".
    pub fn security_protocol(&self) -> &'static str {
        self.security_protocol
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn security_info_defaults_and_builder() {
        let info = SecurityInfo::new("insecure");
        assert_eq!(info.security_protocol(), "insecure");
        assert_eq!(info.security_level(), SecurityLevel::NoSecurity);
        assert_eq!(info.scheme(), "http");

        let tls_info = SecurityInfo::new("tls")
            .with_security_level_and_scheme(SecurityLevel::PrivacyAndIntegrity, "https");
        assert_eq!(tls_info.security_protocol(), "tls");
        assert_eq!(
            tls_info.security_level(),
            SecurityLevel::PrivacyAndIntegrity
        );
        assert_eq!(tls_info.scheme(), "https");
    }

    #[test]
    fn authority_host_port_str() {
        let authority = Authority::new("localhost", None);
        assert_eq!(&authority.host_port_string(), "localhost");

        let authority = Authority::new("localhost", Some(443));
        assert_eq!(&authority.host_port_string(), "localhost:443");

        let authority = Authority::new("127.0.0.1", None);
        assert_eq!(&authority.host_port_string(), "127.0.0.1");

        let authority = Authority::new("127.0.0.1", Some(80));
        assert_eq!(&authority.host_port_string(), "127.0.0.1:80");

        let authority = Authority::new("::1", Some(50051));
        assert_eq!(&authority.host_port_string(), "[::1]:50051");

        let authority = Authority::new("::1", None);
        assert_eq!(&authority.host_port_string(), "[::1]");

        let authority = Authority::new("fe80::1%lo0", None);
        assert_eq!(&authority.host_port_string(), "[fe80::1%lo0]");

        let authority = Authority::new("fe80::1%lo0", Some(80));
        assert_eq!(&authority.host_port_string(), "[fe80::1%lo0]:80");

        // Round-trip bracketed IPv6 without port.
        let authority = Authority::from_host_port_str("[::1]");
        assert_eq!(authority.host(), "::1");
        assert_eq!(authority.port(), None);
        assert_eq!(&authority.host_port_string(), "[::1]");
    }

    #[test]
    fn test_parse_authority() {
        struct TestCase {
            input: &'static str,
            expected: Authority,
        }

        let cases = [
            TestCase {
                input: "localhost:http",
                expected: Authority::new("localhost:http", None),
            },
            TestCase {
                input: "localhost:80",
                expected: Authority::new("localhost", Some(80)),
            },
            TestCase {
                input: "localhost:+80",
                expected: Authority::new("localhost:+80", None),
            },
            TestCase {
                input: "localhost:65536",
                expected: Authority::new("localhost:65536", None),
            },
            // host name with zone identifier.
            TestCase {
                input: "localhost%lo0:80",
                expected: Authority::new("localhost%lo0", Some(80)),
            },
            TestCase {
                input: "localhost%lo0:http",
                expected: Authority::new("localhost%lo0:http", None),
            },
            TestCase {
                input: "[localhost%lo0]:http",
                expected: Authority::new("[localhost%lo0]:http", None),
            },
            TestCase {
                input: "[localhost%lo0]:80",
                expected: Authority::new("[localhost%lo0]:80", None),
            },
            // IP literal
            TestCase {
                input: "127.0.0.1:http",
                expected: Authority::new("127.0.0.1:http", None),
            },
            TestCase {
                input: "127.0.0.1:80",
                expected: Authority::new("127.0.0.1", Some(80)),
            },
            TestCase {
                input: "[127.0.0.1]:80",
                expected: Authority::new("[127.0.0.1]:80", None),
            },
            TestCase {
                input: "[127.0.0.1]",
                expected: Authority::new("[127.0.0.1]", None),
            },
            TestCase {
                input: "[::1]:http",
                expected: Authority::new("[::1]:http", None),
            },
            TestCase {
                input: "[::1]:+80",
                expected: Authority::new("[::1]:+80", None),
            },
            TestCase {
                input: "[::1]:80",
                expected: Authority::new("::1", Some(80)),
            },
            // IP literal with zone identifier.
            TestCase {
                input: "[::1%lo0]:http",
                expected: Authority::new("[::1%lo0]:http", None),
            },
            TestCase {
                input: "[::1%lo0]:80",
                expected: Authority::new("::1%lo0", Some(80)),
            },
            TestCase {
                input: ":http",
                expected: Authority::new(":http", None),
            },
            TestCase {
                input: ":80",
                expected: Authority::new("", Some(80)),
            },
            TestCase {
                input: "grpc.io:",
                expected: Authority::new("grpc.io", None),
            },
            TestCase {
                input: "127.0.0.1:",
                expected: Authority::new("127.0.0.1", None),
            },
            TestCase {
                input: "[::1]:",
                expected: Authority::new("::1", None),
            },
            TestCase {
                input: "grpc.io:https%foo",
                expected: Authority::new("grpc.io:https%foo", None),
            },
            TestCase {
                input: "grpc.io",
                expected: Authority::new("grpc.io", None),
            },
            TestCase {
                input: "127.0.0.1",
                expected: Authority::new("127.0.0.1", None),
            },
            TestCase {
                input: "[::1]",
                expected: Authority::new("::1", None),
            },
            TestCase {
                input: "[fe80::1%lo0]",
                expected: Authority::new("fe80::1%lo0", None),
            },
            TestCase {
                input: "[localhost%lo0]",
                expected: Authority::new("[localhost%lo0]", None),
            },
            TestCase {
                input: "localhost%lo0",
                expected: Authority::new("localhost%lo0", None),
            },
            TestCase {
                input: "::1",
                expected: Authority::new("::1", None),
            },
            TestCase {
                input: "fe80::1%lo0",
                expected: Authority::new("fe80::1%lo0", None),
            },
            TestCase {
                input: "fe80::1%lo0:80",
                expected: Authority::new("fe80::1%lo0:80", None),
            },
            TestCase {
                input: "[foo:bar]",
                expected: Authority::new("foo:bar", None),
            },
            TestCase {
                input: "[foo:bar]baz",
                expected: Authority::new("[foo:bar]baz", None),
            },
            TestCase {
                input: "[foo]bar:baz",
                expected: Authority::new("[foo]bar:baz", None),
            },
            TestCase {
                input: "[foo]bar:80",
                expected: Authority::new("[foo]bar:80", None),
            },
            TestCase {
                input: "[foo[bar]:80",
                expected: Authority::new("[foo[bar]:80", None),
            },
            TestCase {
                input: "[[::1]]",
                expected: Authority::new("[[::1]]", None),
            },
            TestCase {
                input: "[foo]:[bar]:baz",
                expected: Authority::new("[foo]:[bar]:baz", None),
            },
            TestCase {
                input: "[foo]:[bar]baz",
                expected: Authority::new("[foo]:[bar]baz", None),
            },
            TestCase {
                input: "foo[bar]:baz",
                expected: Authority::new("foo[bar]:baz", None),
            },
            TestCase {
                input: "foo[bar]:80",
                expected: Authority::new("foo[bar]:80", None),
            },
            TestCase {
                input: "foo]bar:baz",
                expected: Authority::new("foo]bar:baz", None),
            },
            TestCase {
                input: "foo]bar:80",
                expected: Authority::new("foo]bar:80", None),
            },
            TestCase {
                input: "[]",
                expected: Authority::new("[]", None),
            },
            TestCase {
                input: "[]:80",
                expected: Authority::new("[]:80", None),
            },
        ];

        for TestCase { input, expected } in cases {
            let auth = Authority::from_host_port_str(input);
            assert_eq!(auth, expected, "authority mismatch for {}", input);
        }
    }
}
