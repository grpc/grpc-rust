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

//! gRPC [`ChannelCredentials`](grpc::credentials::ChannelCredentials) and
//! [`ServerCredentials`](grpc::credentials::ServerCredentials) implemented for
//! [`rustls`](https://docs.rs/rustls).
//!
//! > NOTE: This version is a preview and not recommended for any production
//! > use.  All APIs are unstable.  Proceed at your own risk.

use std::io::BufReader;
use std::sync::Arc;

use rustls::crypto::CryptoProvider;
use rustls::pki_types::PrivateKeyDer;
use rustls_pki_types::CertificateDer;
use tokio::sync::watch;
use tokio_rustls::TlsStream;

use grpc::__unstable::credentials::protocol_info_new;
use grpc::__unstable::rt::EndpointIoStream;
use grpc::__unstable::rt::GrpcEndpoint;
use grpc::__unstable::rt::StreamEndpoint;
use grpc::credentials::ProtocolInfo;

pub mod client;
mod key_log;
pub mod server;

mod private {
    /// A zero-sized type used so only the grpc-rustls crate can call or
    /// implement methods with this argument. It is private to this crate.
    pub struct SealedToken;
}

const ALPN_PROTO_STR_H2: &[u8; 2] = b"h2";

/// Represents a X509 certificate chain.
#[derive(Debug, Clone)]
pub struct RootCertificates {
    pem: Vec<u8>,
}

impl RootCertificates {
    /// Parse a PEM encoded X509 Certificate.
    ///
    /// The provided PEM should include at least one PEM encoded certificate.
    pub fn from_pem(pem: impl AsRef<[u8]>) -> Self {
        let pem = pem.as_ref().into();
        Self { pem }
    }

    /// Get a immutable reference to underlying certificate
    fn get_ref(&self) -> &[u8] {
        self.pem.as_slice()
    }
}

/// Represents a private key and X509 certificate chain.
#[derive(Debug, Clone)]
pub struct Identity {
    certs: Vec<u8>,
    key: Vec<u8>,
}

/// Represents an ordered list of identities.
pub type IdentityList = Vec<Identity>;

impl Identity {
    /// Parse a PEM encoded certificate and private key.
    ///
    /// The provided cert must contain at least one PEM encoded certificate.
    pub fn from_pem(cert: impl AsRef<[u8]>, key: impl AsRef<[u8]>) -> Self {
        let cert = cert.as_ref().into();
        let key = key.as_ref().into();
        Self { certs: cert, key }
    }
}

/// A source of configuration or state of type `T` that allows for dynamic
/// updates.
///
/// This trait abstracts over the source of the data (e.g., static memory, file
/// system, network) and provides a uniform interface for consumers to access
/// the current value and subscribe to changes.
///
/// # Sealed Trait
///
/// This trait is **sealed**. It cannot be implemented by downstream crates.
/// Users should rely on the provided implementations (e.g.,
/// [`StaticIdentityProvider`], [`StaticRootCertificatesProvider`]).
pub trait Provider<T> {
    /// Returns a clone of the underlying watch receiver.
    ///
    /// This allows the consumer to observe the current value and await
    /// future updates.
    #[doc(hidden)]
    fn get_receiver(self, _token: private::SealedToken) -> watch::Receiver<T>;
}

/// A provider that supplies a constant, immutable value.
pub struct StaticProvider<T> {
    inner: T,
}

impl<T> StaticProvider<T> {
    /// Creates a new `StaticProvider` with the given fixed value.
    pub fn new(value: T) -> Self {
        Self { inner: value }
    }
}

impl<T> Provider<T> for StaticProvider<T> {
    fn get_receiver(self, _token: private::SealedToken) -> watch::Receiver<T> {
        // We drop the sender (_) immediately.
        // This ensures the receiver sees the initial value but knows
        // no future updates will arrive.
        let (_tx, rx) = watch::channel(self.inner);
        rx
    }
}

/// A provider for a single, fixed set of root certificates.
pub type StaticRootCertificatesProvider = StaticProvider<RootCertificates>;

/// A provider for a single, fixed identity.
pub type StaticIdentityProvider = StaticProvider<Identity>;

static TLS_PROTO_INFO: ProtocolInfo = protocol_info_new("tls");

/// A [`GrpcEndpoint`] that carries TLS over an underlying transport endpoint.
type TlsEndpoint<T> = StreamEndpoint<TlsStream<EndpointIoStream<T>>>;

/// Adapts an established TLS stream into a [`GrpcEndpoint`], inheriting the
/// addresses of the underlying transport.
fn tls_endpoint<T: GrpcEndpoint>(
    stream: impl Into<TlsStream<EndpointIoStream<T>>>,
) -> TlsEndpoint<T> {
    let stream = stream.into();
    let transport = stream.get_ref().0.get_ref();
    let local_addr = transport.local_address().clone();
    let peer_addr = transport.peer_address().clone();
    StreamEndpoint::new(stream, local_addr, peer_addr)
}

/// Returns the [`CryptoProvider`] to use for a set of credentials: the
/// explicitly configured one if set, or else the process-default provider.
/// The result is filtered to only the cipher suites permitted by gRPC.
fn resolve_crypto_provider(
    configured: Option<Arc<CryptoProvider>>,
) -> Result<Arc<CryptoProvider>, String> {
    let provider = configured
        .or_else(|| CryptoProvider::get_default().cloned())
        .ok_or_else(|| {
            "No crypto provider configured. Set one via `with_crypto_provider` or install a \
             process-default provider with `CryptoProvider::install_default`."
                .to_string()
        })?;
    Ok(Arc::new(sanitize_crypto_provider(Arc::unwrap_or_clone(
        provider,
    ))?))
}

fn sanitize_crypto_provider(mut crypto_provider: CryptoProvider) -> Result<CryptoProvider, String> {
    crypto_provider.cipher_suites.retain(|suite| match suite {
        rustls::SupportedCipherSuite::Tls13(_) => true,
        rustls::SupportedCipherSuite::Tls12(suite) => {
            matches!(
                suite.common.suite,
                rustls::CipherSuite::TLS_ECDHE_ECDSA_WITH_AES_128_GCM_SHA256
                    | rustls::CipherSuite::TLS_ECDHE_ECDSA_WITH_AES_256_GCM_SHA384
                    | rustls::CipherSuite::TLS_ECDHE_RSA_WITH_AES_128_GCM_SHA256
                    | rustls::CipherSuite::TLS_ECDHE_RSA_WITH_AES_256_GCM_SHA384
                    | rustls::CipherSuite::TLS_ECDHE_RSA_WITH_CHACHA20_POLY1305_SHA256
                    | rustls::CipherSuite::TLS_ECDHE_ECDSA_WITH_CHACHA20_POLY1305_SHA256
            )
        }
    });

    if crypto_provider.cipher_suites.is_empty() {
        return Err("Crypto provider has no cipher suites matching the security policy (TLS1.3 or TLS1.2+ECDHE)".to_string());
    }

    Ok(crypto_provider)
}

fn parse_certs(pem: &[u8]) -> Result<Vec<CertificateDer<'static>>, String> {
    let mut reader = BufReader::new(pem);
    rustls_pemfile::certs(&mut reader)
        .map(|result| result.map_err(|e| e.to_string()))
        .collect()
}

fn parse_key(pem: &[u8]) -> Result<PrivateKeyDer<'static>, String> {
    let mut reader = BufReader::new(pem);
    loop {
        match rustls_pemfile::read_one(&mut reader).map_err(|e| e.to_string())? {
            Some(rustls_pemfile::Item::Pkcs1Key(key)) => return Ok(key.into()),
            Some(rustls_pemfile::Item::Pkcs8Key(key)) => return Ok(key.into()),
            Some(rustls_pemfile::Item::Sec1Key(key)) => return Ok(key.into()),
            None => return Err("no private key found".to_string()),
            _ => continue,
        }
    }
}
