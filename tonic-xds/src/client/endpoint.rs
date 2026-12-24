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

use crate::common::async_util::BoxFuture;
#[cfg(feature = "_tls-any")]
use crate::xds::cert_provider::{CertProviderRegistry, CertificateProvider};
use crate::xds::resource::circuit_breaking::CircuitBreakingConfig;
use crate::xds::resource::cluster::ClusterResource;
use crate::xds::resource::metadata::XdsMetadata;
use crate::xds::resource::security::ClusterSecurityConfig;
use std::hash::{Hash, Hasher};
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, atomic::AtomicU64, atomic::Ordering};
use std::task::{Context, Poll};
use std::time::Duration;
use tower::{BoxError, Service, load::Load};
use xds_client::ServerConfig;

/// Represents the host part of an endpoint address
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum EndpointHost {
    Ipv4(std::net::Ipv4Addr),
    Ipv6(std::net::Ipv6Addr),
    Hostname(String),
}

impl From<String> for EndpointHost {
    fn from(s: String) -> Self {
        if let Ok(ipv4) = s.parse::<std::net::Ipv4Addr>() {
            EndpointHost::Ipv4(ipv4)
        } else if let Ok(ipv6) = s.parse::<std::net::Ipv6Addr>() {
            EndpointHost::Ipv6(ipv6)
        } else {
            EndpointHost::Hostname(s)
        }
    }
}

/// Represents a validated endpoint address extracted from xDS
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EndpointAddress {
    /// The IP address or hostname
    host: EndpointHost,
    /// The port number
    port: u16,
}

impl EndpointAddress {
    /// Creates a new `EndpointAddress` from a host string and port.
    ///
    /// Attempts to parse the host as an IP address; falls back to hostname.
    pub fn new(host: impl Into<String>, port: u16) -> Self {
        Self {
            host: EndpointHost::from(host.into()),
            port,
        }
    }

    /// The port number.
    pub fn port(&self) -> u16 {
        self.port
    }

    /// Returns the IP address, or `None` if the host is a hostname.
    pub(crate) fn ip(&self) -> Option<IpAddr> {
        match self.host {
            EndpointHost::Ipv4(ip) => Some(IpAddr::V4(ip)),
            EndpointHost::Ipv6(ip) => Some(IpAddr::V6(ip)),
            EndpointHost::Hostname(_) => None,
        }
    }
}

impl std::fmt::Display for EndpointAddress {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.host {
            EndpointHost::Ipv4(ip) => write!(f, "{ip}:{}", self.port),
            EndpointHost::Ipv6(ip) => write!(f, "[{ip}]:{}", self.port),
            EndpointHost::Hostname(h) => write!(f, "{h}:{}", self.port),
        }
    }
}

impl From<SocketAddr> for EndpointAddress {
    fn from(addr: SocketAddr) -> Self {
        match addr {
            SocketAddr::V4(v4_addr) => Self {
                host: EndpointHost::Ipv4(*v4_addr.ip()),
                port: v4_addr.port(),
            },
            SocketAddr::V6(v6_addr) => Self {
                host: EndpointHost::Ipv6(*v6_addr.ip()),
                port: v6_addr.port(),
            },
        }
    }
}

/// A single `LbEndpoint` from EDS.
///
/// Carries what the control plane says about how to reach one backend: its
/// primary [`address`](Self::address), further
/// [`additional_addresses`](Self::additional_addresses) of the same backend
/// (gRFC A61, e.g. an IPv4 address alongside an IPv6 primary), and the
/// [`hostname`](Self::hostname) from `Endpoint.hostname`. The [`Connector`]
/// decides which of these to dial; the built-in connectors dial the primary
/// address.
///
/// Equality and hashing compare only the transport: the primary address,
/// ordered additional addresses and hostname. Changes to metadata, weight
/// or health do not reconnect an endpoint that remains eligible. To inspect
/// every entry, including those sharing a transport, use
/// [`ClusterSnapshot::logical_endpoints`](crate::ClusterSnapshot::logical_endpoints).
#[derive(Debug, Clone)]
pub struct XdsEndpoint {
    transport: EndpointTransport,
    metadata: XdsMetadata,
    weight: Option<u32>,
    health_status: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct EndpointTransport {
    address: EndpointAddress,
    additional_addresses: Vec<EndpointAddress>,
    hostname: Option<String>,
}

impl PartialEq for XdsEndpoint {
    fn eq(&self, other: &Self) -> bool {
        self.transport == other.transport
    }
}

impl Eq for XdsEndpoint {}

impl Hash for XdsEndpoint {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.transport.hash(state);
    }
}

impl XdsEndpoint {
    /// Creates an endpoint with a single address, no hostname, metadata or
    /// weight, and `UNKNOWN` health.
    pub fn new(address: EndpointAddress) -> Self {
        Self {
            transport: EndpointTransport {
                address,
                additional_addresses: Vec::new(),
                hostname: None,
            },
            metadata: XdsMetadata::default(),
            weight: None,
            health_status: 0,
        }
    }

    pub(crate) fn with_lb_attributes(
        mut self,
        metadata: XdsMetadata,
        weight: Option<u32>,
        health_status: i32,
    ) -> Self {
        self.metadata = metadata;
        self.weight = weight;
        self.health_status = health_status;
        self
    }

    /// Sets the additional addresses, replacing any set before.
    #[must_use]
    pub fn with_additional_addresses(
        mut self,
        addresses: impl IntoIterator<Item = EndpointAddress>,
    ) -> Self {
        self.transport.additional_addresses = addresses.into_iter().collect();
        self
    }

    /// Sets the hostname. An empty string clears it, matching how an unset
    /// `Endpoint.hostname` is read.
    #[must_use]
    pub fn with_hostname(mut self, hostname: impl Into<String>) -> Self {
        let hostname = hostname.into();
        self.transport.hostname = (!hostname.is_empty()).then_some(hostname);
        self
    }

    /// The primary address (`Endpoint.address`). The load balancer keys the
    /// endpoint by it.
    pub fn address(&self) -> &EndpointAddress {
        &self.transport.address
    }

    /// The addresses from `Endpoint.additional_addresses` (gRFC A61), in
    /// control-plane order. Empty when the control plane sent none.
    pub fn additional_addresses(&self) -> &[EndpointAddress] {
        &self.transport.additional_addresses
    }

    /// Every address of the endpoint: the primary first, then the additional
    /// ones in control-plane order.
    pub fn addresses(&self) -> impl Iterator<Item = &EndpointAddress> {
        std::iter::once(self.address()).chain(self.additional_addresses())
    }

    /// `Endpoint.hostname`, or `None` when the control plane left it empty.
    ///
    /// xDS does not define it as a dial target, so the built-in connectors
    /// ignore it; a custom [`Connector`] may resolve and dial it instead of the
    /// addresses.
    pub fn hostname(&self) -> Option<&str> {
        self.transport.hostname.as_deref()
    }

    /// This entry's `LbEndpoint.metadata`, empty when omitted.
    pub fn metadata(&self) -> &XdsMetadata {
        &self.metadata
    }

    /// `LbEndpoint.load_balancing_weight` before applying the default of 1.
    /// `None` means the control plane omitted the weight.
    pub fn weight(&self) -> Option<u32> {
        self.weight
    }

    /// The raw `envoy.config.core.v3.HealthStatus` number from
    /// `LbEndpoint.health_status`, including unrecognized values.
    pub fn health_status(&self) -> i32 {
        self.health_status
    }
}

impl From<EndpointAddress> for XdsEndpoint {
    fn from(address: EndpointAddress) -> Self {
        Self::new(address)
    }
}

/// RAII tracker for in-flight requests.
/// This is mainly used to implement endpoint load reporting for load balancing purposes.
#[derive(Clone, Debug, Default)]
struct InFlightTracker {
    in_flight: Arc<AtomicU64>,
}

impl InFlightTracker {
    fn new(in_flight: Arc<AtomicU64>) -> Self {
        in_flight.fetch_add(1, Ordering::Relaxed);
        Self { in_flight }
    }
}

impl Drop for InFlightTracker {
    fn drop(&mut self) {
        self.in_flight.fetch_sub(1, Ordering::Relaxed);
    }
}

/// An endpoint channel for communicating with a single gRPC endpoint, with load reporting support for load balancing.
pub struct EndpointChannel<S> {
    inner: S,
    in_flight: Arc<AtomicU64>,
}

impl<S> EndpointChannel<S> {
    /// Creates a new `EndpointChannel`.
    /// This should be used by xDS implementations to construct channels to individual endpoints.
    pub fn new(inner: S) -> Self {
        Self {
            inner,
            in_flight: Arc::new(AtomicU64::new(0)),
        }
    }
}

impl<S> std::fmt::Debug for EndpointChannel<S> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EndpointChannel")
            .field("in_flight", &self.in_flight.load(Ordering::Relaxed))
            .finish_non_exhaustive()
    }
}

impl<S> Clone for EndpointChannel<S>
where
    S: Clone,
{
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
            in_flight: self.in_flight.clone(),
        }
    }
}

impl<S, Req> Service<Req> for EndpointChannel<S>
where
    S: Service<Req> + Send + 'static,
    S::Future: Send + 'static,
{
    type Response = S::Response;
    type Error = S::Error;
    type Future = BoxFuture<Result<S::Response, S::Error>>;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        self.inner.poll_ready(cx)
    }

    fn call(&mut self, req: Req) -> Self::Future {
        let in_flight = InFlightTracker::new(self.in_flight.clone());
        let fut = self.inner.call(req);

        // -1 when the inner future completes
        Box::pin(async move {
            let _in_flight_guard = in_flight;

            fut.await
        })
    }
}

impl<S> Load for EndpointChannel<S> {
    type Metric = u64;
    fn load(&self) -> Self::Metric {
        self.in_flight.load(Ordering::Relaxed)
    }
}

/// Factory for creating connections to endpoints.
///
/// Implementations capture cluster-level config (TLS, HTTP/2 settings, timeouts)
/// at construction time. The implementation handles retries and concurrency
/// internally — the returned future resolves when a connection is established
/// (or is cancelled by dropping).
pub trait Connector {
    /// The service type produced by this connector.
    type Service;

    /// Connect to the given endpoint.
    ///
    /// The implementation chooses what to dial from the endpoint's addresses
    /// and hostname; see [`XdsEndpoint`].
    fn connect(
        &self,
        endpoint: &XdsEndpoint,
    ) -> crate::common::async_util::BoxFuture<Self::Service>;
}

/// A read-only view of the server and connection options passed to
/// [`ControlPlaneConnector::connect`].
///
/// The server configuration preserves the original URI, including Unix socket
/// paths and scheme-less addresses, before any transport-specific normalization.
#[derive(Debug, Clone, Copy)]
pub struct ControlPlaneConfig<'a> {
    server: &'a ServerConfig,
    keep_alive: Option<(Option<Duration>, Duration)>,
}

impl<'a> ControlPlaneConfig<'a> {
    pub(crate) fn new(
        server: &'a ServerConfig,
        keep_alive: Option<(Option<Duration>, Duration)>,
    ) -> Self {
        Self { server, keep_alive }
    }

    /// The original management-server configuration.
    pub fn server(&self) -> &'a ServerConfig {
        self.server
    }

    /// The explicit HTTP/2 keepalive override, if one was configured.
    ///
    /// `None` leaves the connector's defaults unchanged. `Some((None, timeout))`
    /// disables keepalives. `Some((Some(interval), timeout))` sets the PING
    /// interval and acknowledgement timeout.
    pub fn keep_alive(&self) -> Option<(Option<Duration>, Duration)> {
        self.keep_alive
    }
}

/// Creates tonic channels to xDS management servers.
///
/// Implementations capture shared transport configuration at construction time
/// and own endpoint creation. [`ControlPlaneConfig`] provides the original
/// server URI and connection overrides for each connection attempt, including
/// retries and reconnects.
///
/// Implementations must honor explicit connection overrides or return an error
/// when an override cannot be supported.
///
/// The boxed future makes this trait object-safe, so connectors can be shared
/// as `Arc<dyn ControlPlaneConnector>` without requiring implementations to
/// be cloneable.
pub trait ControlPlaneConnector: Send + Sync + 'static {
    /// Declares whether every channel returned by [`connect`](Self::connect) provides
    /// server authentication, confidentiality, and integrity.
    ///
    /// This is a guarantee about the transport, not the URI scheme or enabled
    /// TLS features. It applies to every connection, including reconnects.
    /// When returning `true`, implementations must fail rather than fall back
    /// to an insecure transport.
    fn is_secure(&self) -> bool;

    /// Create a channel for the management server and connection options.
    ///
    /// The channel may connect lazily. Returns an error if the configuration or
    /// requested overrides cannot be supported. The future must own any state
    /// it needs from `self` and `config`, so it can outlive both references.
    fn connect(
        &self,
        config: ControlPlaneConfig<'_>,
    ) -> BoxFuture<xds_client::Result<tonic::transport::Channel>>;
}

/// A read-only view of a cluster's parsed xDS configuration, handed to
/// [`MakeConnector::make_connector`] so a factory can build a connector
/// tailored to the cluster.
///
/// Besides the cluster name, the view exposes the cluster's parsed TLS
/// settings via its `tls()` accessor (under a TLS feature). The view is
/// otherwise opaque: internal matcher and registry types are never surfaced.
pub struct ClusterConfig<'a> {
    name: &'a str,
    /// Parsed TLS config for the cluster (`None` = plaintext). Crate-internal;
    /// read publicly through `ClusterConfig::tls`.
    pub(crate) security: Option<&'a ClusterSecurityConfig>,
    /// EDS service name of the cluster's endpoints. Crate-internal; keys the
    /// cluster's A32 request counter together with the cluster name.
    pub(crate) eds_service_name: &'a str,
    /// A32 circuit-breaking thresholds. Crate-internal.
    pub(crate) circuit_breaking: CircuitBreakingConfig,
    /// Cert-provider registry. Ambient here so [`ClusterTlsConfig`] can resolve
    /// provider instance names without the caller handling the registry.
    #[cfg(feature = "_tls-any")]
    registry: &'a CertProviderRegistry,
}

impl<'a> ClusterConfig<'a> {
    /// Builds a view over a validated [`ClusterResource`], carrying the
    /// cert-provider registry used to resolve the cluster's TLS providers.
    #[cfg(feature = "_tls-any")]
    pub(crate) fn from_resource(
        cluster: &'a ClusterResource,
        registry: &'a CertProviderRegistry,
    ) -> Self {
        Self {
            name: &cluster.name,
            security: cluster.security.as_ref(),
            eds_service_name: cluster.eds_service_name(),
            circuit_breaking: cluster.circuit_breaking,
            registry,
        }
    }

    /// Builds a view over a validated [`ClusterResource`] (no TLS feature).
    #[cfg(not(feature = "_tls-any"))]
    pub(crate) fn from_resource(cluster: &'a ClusterResource) -> Self {
        Self {
            name: &cluster.name,
            security: cluster.security.as_ref(),
            eds_service_name: cluster.eds_service_name(),
            circuit_breaking: cluster.circuit_breaking,
        }
    }

    /// The cluster name.
    pub fn name(&self) -> &'a str {
        self.name
    }

    /// The cluster's parsed TLS/security configuration, or `None` when the
    /// cluster uses plaintext.
    ///
    /// A custom [`MakeConnector`] uses the returned [`ClusterTlsConfig`] to
    /// build a gRFC-A29-conformant TLS connector —
    /// [`build_verifier`](ClusterTlsConfig::build_verifier) yields the server
    /// certificate verifier and
    /// [`identity_provider`](ClusterTlsConfig::identity_provider) the optional
    /// mTLS identity source — without depending on the crate-internal
    /// cert-provider registry or SAN-matcher types.
    #[cfg(feature = "_tls-any")]
    pub fn tls(&self) -> Option<ClusterTlsConfig<'a>> {
        self.security.map(|security| ClusterTlsConfig {
            security,
            registry: self.registry,
        })
    }
}

/// A read-only view of a cluster's parsed TLS/security configuration.
///
/// Obtained from [`ClusterConfig::tls`]. Lets a custom [`MakeConnector`] build
/// a gRFC-A29-conformant TLS connector without re-implementing SAN matching or
/// certificate-chain validation, and without depending on the crate-internal
/// cert-provider registry or matcher types. The cert-provider registry is
/// resolved internally, so callers never handle it directly.
///
/// Views from the same channel compare equal when their TLS settings match
/// (CA/identity instance names and SAN matchers); views from different
/// channels never compare equal. Identical CDS resources short-circuit via
/// pointer equality.
#[cfg(feature = "_tls-any")]
pub struct ClusterTlsConfig<'a> {
    security: &'a ClusterSecurityConfig,
    registry: &'a CertProviderRegistry,
}

#[cfg(feature = "_tls-any")]
impl PartialEq for ClusterTlsConfig<'_> {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.registry, other.registry)
            && (std::ptr::eq(self.security, other.security) || self.security == other.security)
    }
}

#[cfg(feature = "_tls-any")]
impl Eq for ClusterTlsConfig<'_> {}

#[cfg(feature = "_tls-any")]
impl std::fmt::Debug for ClusterTlsConfig<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ClusterTlsConfig")
            .field("ca_instance_name", &self.ca_instance_name())
            .field("identity_instance_name", &self.identity_instance_name())
            .finish_non_exhaustive()
    }
}

#[cfg(feature = "_tls-any")]
impl ClusterTlsConfig<'_> {
    /// Bootstrap instance name of the CA trust bundle used to validate the
    /// peer's certificate chain.
    pub fn ca_instance_name(&self) -> &str {
        self.security.ca_instance_name()
    }

    /// Bootstrap instance name of the local identity (client certificate).
    /// `Some` implies mTLS is requested for this cluster.
    pub fn identity_instance_name(&self) -> Option<&str> {
        self.security.identity_instance_name()
    }

    /// Build the gRFC-A29 server-certificate verifier for this cluster.
    ///
    /// Returns a rustls [`ServerCertVerifier`] that validates the peer chain
    /// against the CA bundle — re-read from the provider each handshake, so CA
    /// rotation is picked up — and enforces the cluster's SAN matchers.
    ///
    /// Build once per CDS update in [`MakeConnector::make_connector`] and clone
    /// the returned `Arc` per connection; not for the per-request hot path.
    ///
    /// [`ServerCertVerifier`]: crate::ServerCertVerifier
    pub fn build_verifier(
        &self,
    ) -> Result<Arc<dyn rustls::client::danger::ServerCertVerifier>, ClusterTlsError> {
        let ca_provider = self
            .registry
            .get(self.security.ca_instance_name())
            .ok_or_else(|| {
                ClusterTlsError::UnknownCaInstance(self.security.ca_instance_name().to_owned())
            })?
            .clone();
        Ok(self.security.build_verifier(ca_provider))
    }

    /// Resolve the optional mTLS identity provider for this cluster.
    ///
    /// Returns `Ok(None)` when the cluster requests server authentication only
    /// (no client certificate). When `Some`, fetch the identity per connection
    /// (`provider.fetch()`) so identity rotation reaches each new connection.
    pub fn identity_provider(
        &self,
    ) -> Result<Option<Arc<dyn CertificateProvider>>, ClusterTlsError> {
        self.security
            .identity_instance_name()
            .map(|name| {
                self.registry
                    .get(name)
                    .cloned()
                    .ok_or_else(|| ClusterTlsError::UnknownIdentityInstance(name.to_owned()))
            })
            .transpose()
    }
}

/// Errors resolving a cluster's TLS configuration against the cert-provider
/// registry (see [`ClusterTlsConfig`]).
#[cfg(feature = "_tls-any")]
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ClusterTlsError {
    /// The cluster's CA provider instance is not configured in
    /// `bootstrap.certificate_providers`.
    #[error("CA provider instance '{0}' is not configured in bootstrap.certificate_providers")]
    UnknownCaInstance(String),
    /// The cluster's identity provider instance is not configured in
    /// `bootstrap.certificate_providers`.
    #[error(
        "identity provider instance '{0}' is not configured in bootstrap.certificate_providers"
    )]
    UnknownIdentityInstance(String),
}

impl std::fmt::Debug for ClusterConfig<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut dbg = f.debug_struct("ClusterConfig");
        dbg.field("name", &self.name);
        #[cfg(feature = "_tls-any")]
        dbg.field("tls", &self.tls());
        dbg.finish_non_exhaustive()
    }
}

/// Factory for creating per-cluster [`Connector`]s.
///
/// Given a [`ClusterConfig`] view, the implementation builds a [`Connector`]
/// tailored to that cluster (e.g. selecting TLS vs plaintext and wiring the
/// gRFC A29 cert providers). Returning an `Err` rejects the current cluster
/// update; the caller keeps the previously built connector.
///
/// The connector is returned type-erased as `Arc<dyn Connector>` so an
/// implementation can keep its concrete connector type(s) private and hand
/// back different connectors for different clusters without wrapping them in
/// a single enum.
pub trait MakeConnector: Send + Sync + 'static {
    /// The service type produced by the connectors.
    ///
    /// Must be `Send + 'static` because discovery drives it from a spawned
    /// task and streams endpoint changes carrying it across threads, and
    /// `Clone` because a load balancer hands a handle to each concurrent
    /// request it dispatches to the endpoint.
    type Service: Clone + Send + 'static;

    /// Build a connector for the given cluster.
    fn make_connector(
        &self,
        cluster: ClusterConfig<'_>,
    ) -> Result<Arc<dyn Connector<Service = Self::Service> + Send + Sync>, BoxError>;
}
