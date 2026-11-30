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

use crate::client::circuit_breaking::{
    CircuitBreakingMakeConnector, ClusterCircuitBreakerRegistry,
};
use crate::client::cluster::{ClusterChannelFactory, ClusterRef, ConnectSignal};
use crate::client::deadline::{DeadlinePolicy, set_grpc_timeout_header};
use crate::client::endpoint::{EndpointAddress, MakeConnector};
use crate::client::lb::{ClusterDiscovery, TowerP2cClusterChannelFactory, XdsLbService};
use crate::client::loadbalance::cluster_factory::XdsLbClusterChannelFactory;
use crate::client::loadbalance::outcome::{
    GrpcOutcomeClassifier, HttpOutcomeClassifier, OutcomeClassifier,
};
use crate::client::pool::{XdsClientPool, XdsClientPoolBuilder};
use crate::client::pre_lb::{PreLbHook, PreLbInterceptor};
use crate::client::route::{PreRouteInterceptor, Router, XdsRoutingLayer};
use crate::common::async_util::BoxFuture;
use crate::xds::bootstrap::{BootstrapConfig, BootstrapError};
use crate::xds::cache::{CacheWatch, XdsCache, XdsConfigResult};
#[cfg(feature = "_tls-any")]
use crate::xds::cert_provider::{CertProviderError, CertProviderRegistry, CertificateProvider};
use crate::xds::cluster_discovery::{GrpcMakeConnector, XdsClusterDiscovery};
use crate::xds::resource::circuit_breaking::DEFAULT_MAX_REQUESTS;
use crate::xds::resource_manager::XdsResourceManager;
use crate::xds::routing::{DEFAULT_READY_TIMEOUT, XdsRouter};
use crate::{ControlPlaneConnector, TonicCallCredentials, XdsUri};
use http::{Request, Response};
use http_body::Body;
use shared_http_body::SharedBody;
#[cfg(feature = "_tls-any")]
use std::collections::HashMap;
use std::fmt::Debug;
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::Duration;
use tonic::{body::Body as TonicBody, client::GrpcService};
use tower::{BoxError, Service, ServiceBuilder, load::Load, util::BoxCloneSyncService};
use xds_client::{MetricsRecorder, RetryPolicy, XdsClient};

use crate::client::retry::{
    GrpcRetryClassifierFactory, RetryClassifierFactory, RetryLayer, RetrySharedConfig,
};

/// Configuration for building [`XdsChannel`] / [`XdsChannelGrpc`].
#[derive(Clone, Debug)]
pub struct XdsChannelConfig {
    target_uri: XdsUri,
    /// Settings for the pool the channel gets of its own when it is built
    /// without an [`XdsClientPool`]. `None` until one is set.
    xds_client: Option<XdsClientPoolBuilder>,
    default_max_requests: Option<u32>,
    route_ready_timeout: Option<Duration>,
}

impl XdsChannelConfig {
    /// Creates a new config with the given target URI.
    #[must_use]
    pub fn new(target_uri: XdsUri) -> Self {
        Self {
            target_uri,
            xds_client: None,
            default_max_requests: Some(DEFAULT_MAX_REQUESTS),
            route_ready_timeout: Some(DEFAULT_READY_TIMEOUT),
        }
    }

    fn update_xds_client(
        mut self,
        update: impl FnOnce(XdsClientPoolBuilder) -> XdsClientPoolBuilder,
    ) -> Self {
        self.xds_client = Some(update(self.xds_client.unwrap_or_default()));
        self
    }

    /// Sets the bootstrap configuration.
    ///
    /// If not set, the builder falls back to loading from environment
    /// variables (`GRPC_XDS_BOOTSTRAP` or `GRPC_XDS_BOOTSTRAP_CONFIG`).
    #[must_use]
    pub fn with_bootstrap(self, bootstrap: BootstrapConfig) -> Self {
        self.update_xds_client(|settings| settings.with_bootstrap(bootstrap))
    }

    /// Eagerly loads bootstrap configuration from environment variables.
    ///
    /// This is optional — [`XdsChannelBuilder::build_grpc_channel`] falls back
    /// to env vars automatically if no bootstrap is set. Use this method when
    /// you want to surface bootstrap errors at config time rather than build time.
    ///
    /// Reads from `GRPC_XDS_BOOTSTRAP` (file path) first, then falls back to
    /// `GRPC_XDS_BOOTSTRAP_CONFIG` (inline JSON).
    pub fn with_bootstrap_from_env(self) -> Result<Self, BootstrapError> {
        Ok(self.with_bootstrap(BootstrapConfig::from_env()?))
    }

    /// Set per-stream call credentials for the ADS stream (e.g. `google_default`).
    ///
    /// Attached on each (re)connect, only over a secure channel; over an insecure
    /// channel, stream creation fails. Not refreshed mid-stream.
    pub fn with_call_credentials(self, creds: Arc<dyn TonicCallCredentials>) -> Self {
        self.update_xds_client(|settings| settings.with_call_credentials(creds))
    }

    /// Limit the size of a decoded ADS response, in bytes.
    ///
    /// Defaults to tonic's 4 MiB. A control plane whose response exceeds the
    /// limit breaks the stream, so raise it to match the largest resource set
    /// the server sends.
    pub fn with_max_decoding_message_size(self, limit: usize) -> Self {
        self.update_xds_client(|settings| settings.with_max_decoding_message_size(limit))
    }

    /// Limit the size of an encoded ADS request, in bytes.
    ///
    /// Defaults to tonic's `usize::MAX`.
    pub fn with_max_encoding_message_size(self, limit: usize) -> Self {
        self.update_xds_client(|settings| settings.with_max_encoding_message_size(limit))
    }

    /// Configure HTTP/2 keepalives on the ADS connection.
    ///
    /// A PING is sent every `interval`. If no ack arrives within `timeout`, the
    /// connection is closed and the client reconnects and re-subscribes. Pass
    /// `interval = None` to disable keepalives. Defaults to the ADS transport's
    /// keepalive settings.
    ///
    /// gRPC servers by default close connections that PING more often than
    /// every 5 minutes with GOAWAY `too_many_pings` (gRFC A8), so keep
    /// `interval` at or above the control plane's minimum.
    ///
    /// Passed to default and custom connectors through
    /// [`ControlPlaneConfig::keep_alive`](crate::ControlPlaneConfig::keep_alive).
    /// A custom connector must apply an explicit override or return an error if
    /// it cannot support the requested setting.
    pub fn with_ads_keep_alive(self, interval: Option<Duration>, timeout: Duration) -> Self {
        self.update_xds_client(|settings| settings.with_ads_keep_alive(interval, timeout))
    }

    /// Sets the timeout waiting for the initial response to an uncached xDS
    /// resource subscription ([gRFC A57]).
    ///
    /// Defaults to `Some(Duration::from_secs(15))` when unset. Pass `None` to
    /// disable initial-resource timeouts so subscriptions wait indefinitely
    /// while the ADS stream stays open.
    ///
    /// Because this configures the ADS client, setting it alongside
    /// [`XdsChannelBuilder::with_xds_client_pool`] fails channel construction
    /// with [`BuildError::ConflictsWithXdsClientPool`]; configure it on
    /// [`XdsClientPoolBuilder::with_resource_initial_timeout`] instead.
    ///
    /// [gRFC A57]: https://github.com/grpc/proposal/blob/master/A57-xds-client-failure-mode-behavior.md
    #[must_use]
    pub fn with_resource_initial_timeout(self, timeout: Option<Duration>) -> Self {
        self.update_xds_client(|settings| settings.with_resource_initial_timeout(timeout))
    }

    /// Sets the exponential backoff [`RetryPolicy`] used when reconnecting a
    /// broken ADS stream.
    ///
    /// Defaults to [`RetryPolicy::default()`] (1s initial backoff, 2x
    /// multiplier, 30s max, 0.2 jitter).
    ///
    /// Because this configures the ADS client, setting it alongside
    /// [`XdsChannelBuilder::with_xds_client_pool`] fails channel construction
    /// with [`BuildError::ConflictsWithXdsClientPool`]; configure it on
    /// [`XdsClientPoolBuilder::with_ads_retry_policy`] instead.
    #[must_use]
    pub fn with_ads_retry_policy(self, policy: RetryPolicy) -> Self {
        self.update_xds_client(|settings| settings.with_ads_retry_policy(policy))
    }

    /// Sets how long an RPC waits on a cold channel for the initial LDS/RDS
    /// route configuration before failing with `UNAVAILABLE`.
    ///
    /// Defaults to `Some(Duration::from_secs(30))`. Pass `None` to disable the
    /// router's internal cold-start timer so RPCs wait until route
    /// configuration arrives or the caller's per-RPC deadline (`grpc-timeout`)
    /// expires.
    #[must_use]
    pub fn with_route_ready_timeout(mut self, timeout: Option<Duration>) -> Self {
        self.route_ready_timeout = timeout;
        self
    }

    /// Sets the fallback per-cluster `max_requests` circuit-breaking limit
    /// ([gRFC A32]) applied when a CDS `Cluster` omits `circuit_breakers` (or
    /// omits a `DEFAULT`-priority `max_requests` threshold).
    ///
    /// Defaults to `Some(1024)` per gRFC A32. Pass `None` to disable fallback
    /// circuit breaking for clusters that do not specify `max_requests` in CDS;
    /// an explicit `max_requests` configured on a CDS `Cluster` (including
    /// `0`) is still enforced, and in-flight requests are still counted toward
    /// the process-wide cluster counter.
    ///
    /// [gRFC A32]: https://github.com/grpc/proposal/blob/master/A32-xds-circuit-breaking.md
    #[must_use]
    pub fn with_default_max_requests(mut self, max_requests: Option<u32>) -> Self {
        self.default_max_requests = max_requests;
        self
    }
}

/// Errors that can occur when building an [`XdsChannel`].
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum BuildError {
    /// Bootstrap configuration could not be loaded.
    #[error("bootstrap: {0}")]
    Bootstrap(#[from] BootstrapError),
    /// A `certificate_providers` entry in the bootstrap failed to initialize.
    #[cfg(feature = "_tls-any")]
    #[error("certificate provider: {0}")]
    CertProvider(#[from] CertProviderError),
    /// A65 ADS TLS certificate files failed to initialize.
    #[cfg(feature = "_tls-any")]
    #[error("ADS TLS credentials: {0}")]
    AdsTls(#[source] CertProviderError),
    /// The channel takes its xDS client from an [`XdsClientPool`] but also
    /// sets the bootstrap, an ADS setting, or a metrics recorder; set them on
    /// the pool instead.
    #[error("xDS client settings must be set on the XdsClientPool, not the channel")]
    ConflictsWithXdsClientPool,
    /// A non-gRPC channel was built with a
    /// [pre-LB interceptor](XdsChannelBuilder::with_pre_lb_interceptor), which
    /// only gRPC channels support.
    #[error("a pre-LB interceptor is only supported on gRPC channels")]
    PreLbInterceptorRequiresGrpc,
}

/// Holds owned resources whose background tasks must live as long as the channel.
///
/// Owned by the state every [`XdsChannel`] clone shares. When the last clone
/// drops, the resource manager cascade task (which owns the [`XdsCache`]
/// writer) and ADS worker are aborted.
///
/// A pooled client is shared with other channels and stops only once all of
/// them have dropped it.
struct XdsChannelResources {
    _resource_manager: XdsResourceManager,
    _xds_client: Arc<XdsClient>,
}

/// xDS runtime built once from bootstrap (cache, ADS client, resource manager,
/// and — under a TLS feature — the cert-provider registry), shared by
/// [`XdsChannelBuilder::build_grpc_channel`] and
/// [`XdsChannelBuilder::build_transport_channel`].
struct XdsRuntimeParts {
    cache: Arc<XdsCache>,
    xds_client: Arc<XdsClient>,
    resource_manager: XdsResourceManager,
    #[cfg(feature = "_tls-any")]
    cert_provider_registry: Arc<CertProviderRegistry>,
}

/// `XdsChannel` is an xDS-capable [`tower::Service`] implementation.
///
/// It routes requests according to the xDS configuration that it fetches from the xDS management server.
/// The routing implementation is based on the [Google gRPC xDS features](https://grpc.github.io/grpc/core/md_doc_grpc_xds_features.html).
///
/// A new channel resolves its xDS configuration right away, but runs a
/// cluster's load balancer only while requests wait on it.
/// [`connect`](Self::connect), or the first request, starts connecting ahead of
/// traffic; [`xds_config`](Self::xds_config) shows what there is to connect to.
///
/// `Send + Sync + Clone`; clones are cheap and share one xDS runtime.
pub struct XdsChannel<B, ResBody> {
    inner: BoxCloneSyncService<Request<B>, Response<ResBody>, BoxError>,
    shared: Arc<ChannelShared>,
}

/// State shared by every clone of an [`XdsChannel`].
struct ChannelShared {
    config: Arc<XdsChannelConfig>,
    connect: ConnectSignal,
    cache: Arc<XdsCache>,
    /// Keeps background tasks alive. `None` when built from parts in tests.
    _resources: Option<XdsChannelResources>,
}

impl<B, ResBody> XdsChannel<B, ResBody> {
    /// Starts connecting to the endpoints of every cluster the route
    /// configuration references, without waiting for any connection, like
    /// gRPC's `ClientConn.Connect`. Idempotent; the first request has the same
    /// effect.
    ///
    /// Each cluster's load balancer then runs ahead of traffic, handing
    /// endpoints to the [`MakeConnector`]'s connector as they're discovered,
    /// including ones added later. The built-in connector's connections dial
    /// on their first request; a custom [`MakeConnector`] can dial eagerly.
    pub fn connect(&self) {
        self.shared.connect.set();
    }

    /// Watches the xDS configuration the channel routes requests by: the
    /// matched route configuration's clusters and their endpoints.
    ///
    /// Together with a custom [`MakeConnector`], this tells when every
    /// endpoint has been connected after [`connect`](Self::connect).
    pub fn xds_config(&self) -> CacheWatch<XdsConfigResult> {
        self.shared.cache.watch()
    }
}

#[allow(clippy::missing_fields_in_debug)]
impl<B, ResBody> Debug for XdsChannel<B, ResBody> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("XdsChannel")
            .field("config", &self.shared.config)
            .finish()
    }
}

impl<B, ResBody> Clone for XdsChannel<B, ResBody> {
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
            shared: Arc::clone(&self.shared),
        }
    }
}

impl<B, ResBody> Service<Request<B>> for XdsChannel<B, ResBody> {
    type Response = Response<ResBody>;
    type Error = BoxError;
    type Future = BoxFuture<Result<Response<ResBody>, BoxError>>;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        self.inner.poll_ready(cx)
    }

    fn call(&mut self, request: Request<B>) -> Self::Future {
        self.shared.connect.set();
        self.inner.call(request)
    }
}

/// An [`XdsChannel`] over an arbitrary transport body pair.
///
/// Generalizes [`XdsChannelGrpc`] to any request/response body: the channel is
/// a `Service<Request<B>, Response = Response<ResBody>>`. The routing, retry,
/// and load-balancing stack is identical to the gRPC channel; only the endpoint
/// transport differs. The body handed to the endpoint transport is the
/// retry-buffered [`SharedBody<B>`] so failed attempts can be replayed.
///
/// `Send + Sync + Clone`; cloning is cheap (the inner stack is
/// reference-counted).
pub type XdsTransportChannel<B, ResBody> = XdsChannel<B, ResBody>;

/// A [`tonic::client::GrpcService`] implementation that can route and load-balance
/// gRPC requests based on xDS configuration.
///
/// `Send + Sync + Clone`. Cloning is cheap (the inner service stack is
/// reference-counted); callers that need exclusive access for
/// [`tower::Service::call`] should clone per call site rather than share a
/// single instance through a lock.
pub type XdsChannelGrpc = XdsTransportChannel<TonicBody, TonicBody>;

// Static assertions: XdsChannelGrpc implements GrpcService and is shareable
// across tasks (Send + Sync).
const _: fn() = || {
    fn assert_grpc_service<T: GrpcService<TonicBody>>() {}
    fn assert_send_sync<T: Send + Sync>() {}
    assert_grpc_service::<XdsChannelGrpc>();
    assert_send_sync::<XdsChannelGrpc>();
    assert_send_sync::<XdsChannelBuilder>();
};

/// Builder for creating an [`XdsChannel`] or [`XdsChannelGrpc`].
#[derive(Clone)]
pub struct XdsChannelBuilder {
    config: Arc<XdsChannelConfig>,
    recorder: Option<Arc<dyn MetricsRecorder>>,
    pre_route: Option<Arc<dyn PreRouteInterceptor>>,
    pre_lb: Option<Arc<dyn PreLbInterceptor>>,
    retry_classifier_factory: Option<Arc<dyn RetryClassifierFactory>>,
    lb_backend: LbBackend,
    xds_client_pool: Option<XdsClientPool>,
    xds_client_key: Option<String>,
    #[cfg(feature = "_tls-any")]
    cert_providers: HashMap<String, Arc<dyn CertificateProvider>>,
}

impl Debug for XdsChannelBuilder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut s = f.debug_struct("XdsChannelBuilder");
        s.field("config", &self.config)
            .field(
                "recorder",
                &self
                    .recorder
                    .as_deref()
                    .map_or("None", |r| std::any::type_name_of_val(r)),
            )
            .field(
                "pre_route",
                &self
                    .pre_route
                    .as_deref()
                    .map_or("None", |i| std::any::type_name_of_val(i)),
            )
            .field(
                "pre_lb",
                &self
                    .pre_lb
                    .as_deref()
                    .map_or("None", |i| std::any::type_name_of_val(i)),
            )
            .field(
                "retry_classifier_factory",
                &self
                    .retry_classifier_factory
                    .as_deref()
                    .map_or("None", |f| std::any::type_name_of_val(f)),
            )
            .field("xds_client_pool", &self.xds_client_pool)
            .field("xds_client_key", &self.xds_client_key);
        #[cfg(feature = "_tls-any")]
        s.field(
            "cert_providers",
            &self.cert_providers.keys().collect::<Vec<_>>(),
        );
        s.finish()
    }
}

impl XdsChannelBuilder {
    /// Creates a builder from a channel configuration.
    #[must_use]
    pub fn new(config: XdsChannelConfig) -> Self {
        Self {
            config: Arc::new(config),
            recorder: None,
            pre_route: None,
            pre_lb: None,
            retry_classifier_factory: None,
            lb_backend: LbBackend::default(),
            xds_client_pool: None,
            xds_client_key: None,
            #[cfg(feature = "_tls-any")]
            cert_providers: HashMap::new(),
        }
    }

    /// Sets the [`MetricsRecorder`] backend that receives the gRFC A78 xDS
    /// client metrics emitted by the underlying [`XdsClient`].
    ///
    /// By default no recorder is configured and metric emission is skipped.
    /// With the `otel` feature, `with_otel_metrics` provides a one-call
    /// OpenTelemetry setup.
    #[must_use]
    pub fn with_metrics_recorder(mut self, recorder: Arc<dyn MetricsRecorder>) -> Self {
        self.recorder = Some(recorder);
        self
    }

    /// Registers a [`PreRouteInterceptor`] that runs before route selection.
    ///
    /// The routing layer takes a `RouteConfiguration` snapshot for each request;
    /// when an interceptor is registered, it is invoked inline against that
    /// snapshot before matching, and may mutate request headers (using the
    /// config's [`RouteConfigMetadata`](crate::RouteConfigMetadata)) so the
    /// router matches on the result. This enables config-driven request
    /// transformation such as computing a partition/shard key and injecting a
    /// routing header. The interceptor and the router observe the same snapshot.
    #[must_use]
    pub fn with_pre_route_interceptor(mut self, interceptor: Arc<dyn PreRouteInterceptor>) -> Self {
        self.pre_route = Some(interceptor);
        self
    }

    /// Registers a [`PreLbInterceptor`] that runs on every attempt of a call,
    /// after routing and the retry layer, just before the routed cluster's
    /// load balancer.
    ///
    /// The interceptor gets the attempt's request and its
    /// [`RoutedCluster`](crate::RoutedCluster), whose CDS config comes from
    /// the routing snapshot that selected the route.
    /// [`Continue`](crate::PreLbAction::Continue) sends the request, possibly
    /// modified, on to the cluster's load balancer.
    /// [`Override`](crate::PreLbAction::Override) completes the attempt with
    /// the interceptor's own future instead, bypassing the cluster's load
    /// balancer and with it outlier detection, gRFC A32 circuit breaking, and
    /// per-endpoint load tracking. The retry layer treats both results alike,
    /// so a retried call runs the interceptor again.
    ///
    /// The interceptor runs inline, so it should not block. The call's
    /// deadline drops an overriding future when it expires, so that future
    /// must be cancel-safe.
    ///
    /// The interceptor does not run when routing fails or the routed cluster's
    /// CDS resource failed; the call fails as it would without it. It does run
    /// when only the cluster's endpoints (EDS) failed: `Continue` then fails the
    /// attempt with `UNAVAILABLE` and the cluster's resolution note, while
    /// `Override` can still complete it.
    ///
    /// Only gRPC channels support it;
    /// [`build_transport_channel`](Self::build_transport_channel) fails with
    /// [`BuildError::PreLbInterceptorRequiresGrpc`] when one is set.
    ///
    /// Annotate a closure's `&RoutedCluster` argument:
    ///
    /// ```rust,no_run
    /// # fn example(builder: tonic_xds::XdsChannelBuilder, dev_host: tonic::transport::Channel) {
    /// use std::sync::Arc;
    /// use tonic_xds::{PreLbAction, RoutedCluster};
    /// use tower::ServiceExt;
    ///
    /// // Sends attempts that carry `x-dev-host` to `dev_host` instead.
    /// let builder = builder.with_pre_lb_interceptor(Arc::new(
    ///     move |request: http::Request<_>, _: &RoutedCluster| {
    ///         if !request.headers().contains_key("x-dev-host") {
    ///             return PreLbAction::Continue(request);
    ///         }
    ///         let response = dev_host.clone().oneshot(request);
    ///         PreLbAction::Override(Box::pin(async move { Ok(response.await?) }))
    ///     },
    /// ));
    /// # }
    /// ```
    #[must_use]
    pub fn with_pre_lb_interceptor(mut self, interceptor: Arc<dyn PreLbInterceptor>) -> Self {
        self.pre_lb = Some(interceptor);
        self
    }

    /// Overrides the [`RetryClassifierFactory`] used to compile per-route retry
    /// policies from RDS. By default (`None`) the gRPC
    /// [`GrpcRetryClassifierFactory`](crate::GrpcRetryClassifierFactory) is used.
    ///
    /// A non-gRPC transport supplies its own factory so a route's Envoy
    /// `retry_on` conditions are interpreted for that transport and produce the
    /// matching [`RetryClassifier`](crate::RetryClassifier).
    #[must_use]
    pub fn with_retry_classifier_factory(
        mut self,
        factory: Arc<dyn RetryClassifierFactory>,
    ) -> Self {
        self.retry_classifier_factory = Some(factory);
        self
    }

    /// Selects the per-cluster load-balancer implementation. Defaults to
    /// [`LbBackend::TowerP2c`].
    ///
    /// Both backends are always compiled, and the channel types are identical,
    /// so switching needs no other code change.
    #[must_use]
    pub fn with_lb_backend(mut self, backend: LbBackend) -> Self {
        self.lb_backend = backend;
        self
    }

    /// Takes the channel's xDS client from `pool`, sharing it, and its ADS
    /// stream, with every other channel that uses the same pool and key.
    ///
    /// The key defaults to the channel's target URI, as in gRFC A71; override
    /// it with [`with_xds_client_key`](Self::with_xds_client_key). Without a
    /// pool, the channel gets one of its own, built from the settings below,
    /// so its client is not shared.
    ///
    /// The pool supplies the bootstrap and ADS settings, so the build fails
    /// with [`BuildError::ConflictsWithXdsClientPool`] if the channel also sets
    /// any of them: [`XdsChannelConfig::with_bootstrap`], the
    /// `XdsChannelConfig` call-credential, message-size, ADS keepalive,
    /// resource-initial-timeout, or ADS retry-policy settings,
    /// [`with_control_plane_connector`](Self::with_control_plane_connector),
    /// or [`with_metrics_recorder`](Self::with_metrics_recorder). Per-channel
    /// data-plane settings such as
    /// [`XdsChannelConfig::with_route_ready_timeout`] and
    /// [`XdsChannelConfig::with_default_max_requests`] remain allowed.
    #[must_use]
    pub fn with_xds_client_pool(mut self, pool: XdsClientPool) -> Self {
        self.xds_client_pool = Some(pool);
        self
    }

    /// Overrides the key the channel looks up in its
    /// [`XdsClientPool`]. Defaults to the channel's target URI.
    ///
    /// Channels that use the same pool and key share one xDS client, so
    /// passing one key for every channel shares a single client across the
    /// process. A channel without a
    /// [`with_xds_client_pool`](Self::with_xds_client_pool) has a pool of its
    /// own, so its key shares nothing.
    #[must_use]
    pub fn with_xds_client_key(mut self, key: impl Into<String>) -> Self {
        self.xds_client_key = Some(key.into());
        self
    }

    /// Registers a custom [`CertificateProvider`] under an xDS certificate
    /// provider instance name, resolved by CDS `UpstreamTlsContext` references.
    /// Shadows a bootstrap `file_watcher` instance of the same name.
    ///
    /// [`CertificateProvider`]: crate::CertificateProvider
    #[cfg(feature = "_tls-any")]
    #[must_use]
    pub fn with_certificate_provider(
        mut self,
        instance_name: impl Into<String>,
        provider: Arc<dyn CertificateProvider>,
    ) -> Self {
        self.cert_providers.insert(instance_name.into(), provider);
        self
    }

    /// Uses a custom [`ControlPlaneConnector`] for the xDS management server.
    ///
    /// Backend connections are unaffected. The connector receives the original
    /// server configuration and owns URI handling, security, and connection
    /// settings, including UDS paths, TLS, timeouts, and keepalives. Custom
    /// connectors work with or without a TLS feature enabled.
    ///
    /// The connector must declare its security through
    /// [`is_secure`](crate::ControlPlaneConnector::is_secure). Connectors declaring
    /// an insecure transport are rejected when bootstrap, an HTTPS URI, or call
    /// credentials require a secure transport. The declaration is trusted, not
    /// independently verified. Call credentials are attached to each ADS stream
    /// over the connector's channel.
    ///
    /// Connection overrides such as [`XdsChannelConfig::with_ads_keep_alive`]
    /// are provided in [`ControlPlaneConfig`](crate::ControlPlaneConfig).
    /// The connector must apply requested overrides or return an error.
    ///
    /// With a shared [`XdsClientPool`], set the connector on
    /// [`XdsClientPoolBuilder::with_control_plane_connector`] instead.
    #[must_use]
    pub fn with_control_plane_connector<C>(mut self, connector: C) -> Self
    where
        C: ControlPlaneConnector,
    {
        self.config = Arc::new(
            self.config
                .as_ref()
                .clone()
                .update_xds_client(|settings| settings.with_control_plane_connector(connector)),
        );
        self
    }

    /// Emits the gRFC A78 xDS client metrics through an OpenTelemetry `Meter`.
    ///
    /// Convenience wrapper over
    /// [`with_metrics_recorder`](Self::with_metrics_recorder) that installs an
    /// [`OtelMetricsRecorder`](xds_client_opentelemetry::OtelMetricsRecorder) from
    /// the companion `xds-client-opentelemetry` crate. Requires the `otel` feature.
    #[cfg(feature = "otel")]
    #[must_use]
    pub fn with_otel_metrics(self, meter: opentelemetry::metrics::Meter) -> Self {
        self.with_metrics_recorder(Arc::new(
            xds_client_opentelemetry::OtelMetricsRecorder::new(meter),
        ))
    }

    fn build_tonic_grpc_channel(&self) -> Result<XdsChannelGrpc, BuildError> {
        self.build_grpc_channel_with_connector(GrpcMakeConnector::new())
    }

    /// Builds the transport-agnostic xDS runtime (cache, ADS client, resource
    /// manager, and — under a TLS feature — the cert-provider registry) from
    /// bootstrap. Shared by the gRPC and transport-generic build entry points.
    fn build_xds_parts(&self) -> Result<XdsRuntimeParts, BuildError> {
        let pool = match &self.xds_client_pool {
            Some(_) if self.config.xds_client.is_some() || self.recorder.is_some() => {
                return Err(BuildError::ConflictsWithXdsClientPool);
            }
            Some(pool) => pool.clone(),
            None => {
                let mut settings = self.config.xds_client.clone().unwrap_or_default();
                if let Some(recorder) = self.recorder.clone() {
                    settings = settings.with_metrics_recorder(recorder);
                }
                settings.build()?
            }
        };
        let target = self.config.target_uri.to_string();
        let key = self.xds_client_key.as_deref().unwrap_or(&target);

        let listener_name = self.config.target_uri.target.clone();

        #[cfg(feature = "_tls-any")]
        let cert_provider_registry = Arc::new(CertProviderRegistry::from_bootstrap(
            &pool.bootstrap().certificate_providers,
            self.cert_providers.clone(),
        )?);

        let xds_client = pool.get_or_create(key)?;

        let cache = Arc::new(XdsCache::new());
        let resource_manager = XdsResourceManager::new(
            (*xds_client).clone(),
            cache.clone(),
            listener_name,
            self.authority(),
        );

        Ok(XdsRuntimeParts {
            cache,
            xds_client,
            resource_manager,
            #[cfg(feature = "_tls-any")]
            cert_provider_registry,
        })
    }

    /// Wires the shared routing / retry / load-balancing stack from a pre-built
    /// [`XdsRuntimeParts`] and a caller-chosen connector, type-erasing it into an
    /// [`XdsTransportChannel`]. Both the gRPC and transport-generic entry points
    /// funnel through here; the connector, the `to_endpoint_req` body
    /// reconstruction, and the `fallback_retry` config differ per transport.
    ///
    /// `fallback_retry` is applied to requests that carry no per-route retry
    /// config; callers pass a transport-appropriate default (see
    /// [`RetrySharedConfig::grpc_default`] vs
    /// [`RetrySharedConfig::connection_default`]). `deadline` likewise picks
    /// how much of the call deadline the transport can enforce (see
    /// [`DeadlinePolicy::grpc`] vs [`DeadlinePolicy::headers_only`]).
    /// `pre_lb` is the pre-LB interceptor, which only the gRPC path supplies.
    #[allow(clippy::too_many_arguments)]
    fn build_channel<MC, B, ReqBody, ResBody, F>(
        &self,
        parts: XdsRuntimeParts,
        make_connector: MC,
        to_endpoint_req: F,
        fallback_retry: Arc<RetrySharedConfig>,
        deadline: DeadlinePolicy<ResBody>,
        outcome_classifier: Arc<dyn OutcomeClassifier>,
        pre_lb: Option<Arc<dyn PreLbInterceptor<ReqBody, ResBody>>>,
    ) -> XdsTransportChannel<B, ResBody>
    where
        MC: MakeConnector,
        MC::Service: Service<
                Request<ReqBody>,
                Response = Response<ResBody>,
                Error: Into<BoxError>,
                Future: Send + 'static,
            > + Load<Metric: Debug + PartialOrd>,
        F: Fn(Request<SharedBody<B>>) -> Request<ReqBody> + Clone + Send + Sync + 'static,
        B: Body + Unpin + Send + 'static,
        B::Data: Clone + Send + Sync,
        B::Error: Clone + Send + Sync,
        ReqBody: Send + 'static,
        ResBody: Send + 'static,
    {
        let cluster_factory = self.lb_backend.cluster_factory::<MC, ReqBody, ResBody>(
            make_connector,
            #[cfg(feature = "_tls-any")]
            parts.cert_provider_registry.clone(),
            outcome_classifier,
        );
        self.build_channel_with_factory::<B, ReqBody, ResBody, _>(
            parts,
            cluster_factory,
            to_endpoint_req,
            fallback_retry,
            deadline,
            pre_lb,
        )
    }

    /// [`build_channel`](Self::build_channel) with the load-balancer backend
    /// supplied rather than selected by feature, so tests can drive the real
    /// xDS runtime against either one.
    fn build_channel_with_factory<B, ReqBody, ResBody, F>(
        &self,
        parts: XdsRuntimeParts,
        cluster_factory: Arc<dyn ClusterChannelFactory<Request<ReqBody>, Response<ResBody>>>,
        to_endpoint_req: F,
        fallback_retry: Arc<RetrySharedConfig>,
        deadline: DeadlinePolicy<ResBody>,
        pre_lb: Option<Arc<dyn PreLbInterceptor<ReqBody, ResBody>>>,
    ) -> XdsTransportChannel<B, ResBody>
    where
        F: Fn(Request<SharedBody<B>>) -> Request<ReqBody> + Clone + Send + Sync + 'static,
        B: Body + Unpin + Send + 'static,
        B::Data: Clone + Send + Sync,
        B::Error: Clone + Send + Sync,
        ReqBody: Send + 'static,
        ResBody: Send + 'static,
    {
        let retry_factory = self
            .retry_classifier_factory
            .clone()
            .unwrap_or_else(|| Arc::new(GrpcRetryClassifierFactory));
        let connect = ConnectSignal::default();
        let router: Arc<dyn Router> = Arc::new(XdsRouter::new(
            &parts.cache,
            retry_factory,
            self.config.route_ready_timeout,
            pre_lb.is_some(),
            {
                let connect = connect.clone();
                move |name, watches| {
                    let channel = cluster_factory.make(name, watches, connect.clone());
                    ClusterRef::from_channel(name, channel)
                }
            },
        ));

        // Fallback retry config for requests that carry no per-route config
        // (non-xDS callers, or a route with no retry policy). The caller supplies
        // a transport-appropriate default: the gRPC path stamps the
        // `grpc-previous-rpc-attempts` header on connection retries, while
        // transport-generic callers retry connection errors without it. Per-route
        // configs come from RDS via the request's `RouteDecision`; see `RetryLayer`.
        let retry_layer = RetryLayer::new(fallback_retry);

        let resources = XdsChannelResources {
            _resource_manager: parts.resource_manager,
            _xds_client: parts.xds_client,
        };
        let pre_lb = pre_lb.map(|interceptor| {
            Arc::new(PreLbHook::new(
                interceptor,
                #[cfg(feature = "_tls-any")]
                parts.cert_provider_registry,
            ))
        });

        let routing_layer =
            XdsRoutingLayer::new(router, self.pre_route.clone(), self.authority(), deadline);
        self.assemble_channel_stack::<B, ReqBody, ResBody, _>(
            routing_layer,
            retry_layer,
            to_endpoint_req,
            pre_lb,
            connect,
            parts.cache,
            Some(resources),
        )
    }

    /// gRPC specialization of [`build_channel`](Self::build_channel) with the
    /// built-in tonic `Channel` connector. Separated so tests can inject a
    /// disconnected `XdsClient` and a pre-populated cache via
    /// [`XdsRuntimeParts`].
    #[cfg(test)]
    fn build_grpc_channel_from_runtime(&self, parts: XdsRuntimeParts) -> XdsChannelGrpc {
        self.build_grpc_channel_from_runtime_with(parts, GrpcMakeConnector::new())
    }

    /// gRPC specialization of [`build_channel`](Self::build_channel): applies
    /// gRPC retry, deadline and outcome semantics, and reconstructs each
    /// endpoint request body as [`TonicBody`].
    ///
    /// Only this path enforces gRFC A32 circuit breaking (see
    /// [`grpc_make_connector`]), whichever connector is supplied;
    /// transport-generic channels are not limited.
    fn build_grpc_channel_from_runtime_with<MC>(
        &self,
        parts: XdsRuntimeParts,
        make_connector: MC,
    ) -> XdsChannelGrpc
    where
        MC: MakeConnector,
        MC::Service: Service<
                Request<TonicBody>,
                Response = Response<TonicBody>,
                Error: Into<BoxError>,
                Future: Send + 'static,
            > + Load<Metric: Debug + PartialOrd>,
    {
        self.build_channel::<_, TonicBody, TonicBody, TonicBody, _>(
            parts,
            grpc_make_connector(
                make_connector,
                ClusterCircuitBreakerRegistry::with_default_max_requests(
                    self.config.default_max_requests,
                ),
            ),
            grpc_endpoint_request,
            Arc::new(RetrySharedConfig::grpc_default()),
            DeadlinePolicy::grpc(),
            Arc::new(GrpcOutcomeClassifier),
            self.pre_lb.clone(),
        )
    }

    /// Assembles the routing / retry / load-balancing service stack shared by
    /// every transport into an [`XdsTransportChannel`].
    ///
    /// The stack is, outermost to innermost: the routing layer (stamps the
    /// matched `RouteDecision`, and bounds the whole call by the app and xDS
    /// deadlines, from the wait for a route config through every retry), the
    /// retry layer (buffers the body into [`SharedBody`] and retries per the
    /// route's config), a
    /// `map_request` that reconstructs the endpoint's request body from the
    /// buffered `SharedBody`, and the load balancer that dispatches to the
    /// cluster client carried by the request's `RouteDecision`, after running
    /// the `pre_lb` interceptor, if any.
    ///
    /// `to_endpoint_req` adapts `Request<SharedBody<B>>` to the endpoint's
    /// `Request<ReqBody>`: the built-in gRPC path rewraps into [`TonicBody`]
    /// (and advertises the remaining deadline), while transport-generic callers
    /// pass the body through unchanged (`ReqBody = SharedBody<B>`).
    ///
    /// `connect` must be the signal the router's cluster channels were built
    /// with, and `cache` the one it watches.
    #[allow(clippy::too_many_arguments)]
    fn assemble_channel_stack<B, ReqBody, ResBody, F>(
        &self,
        routing_layer: XdsRoutingLayer<ResBody>,
        retry_layer: RetryLayer,
        to_endpoint_req: F,
        pre_lb: Option<Arc<PreLbHook<ReqBody, ResBody>>>,
        connect: ConnectSignal,
        cache: Arc<XdsCache>,
        resources: Option<XdsChannelResources>,
    ) -> XdsTransportChannel<B, ResBody>
    where
        F: Fn(Request<SharedBody<B>>) -> Request<ReqBody> + Clone + Send + Sync + 'static,
        B: Body + Unpin + Send + 'static,
        B::Data: Clone + Send + Sync,
        B::Error: Clone + Send + Sync,
        ReqBody: Send + 'static,
        ResBody: Send + 'static,
    {
        let lb_service = XdsLbService::new(pre_lb);
        let inner = ServiceBuilder::new()
            .layer(routing_layer)
            .layer(retry_layer)
            .map_request(to_endpoint_req)
            .service(lb_service);

        XdsChannel {
            inner: BoxCloneSyncService::new(inner),
            shared: Arc::new(ChannelShared {
                config: self.config.clone(),
                connect,
                cache,
                _resources: resources,
            }),
        }
    }

    /// Builds an `XdsChannelGrpc`, which is a type-erased gRPC channel.
    ///
    /// This is the gRPC specialization of
    /// [`build_transport_channel`](Self::build_transport_channel).
    pub fn build_grpc_channel(&self) -> Result<XdsChannelGrpc, BuildError> {
        self.build_tonic_grpc_channel()
    }

    /// Builds an `XdsChannelGrpc` whose endpoint connections come from a
    /// custom [`MakeConnector`].
    ///
    /// Routing, retry, timeouts, load balancing and gRFC A32 circuit breaking
    /// are exactly those of [`build_grpc_channel`](Self::build_grpc_channel);
    /// only the connector differs. Each [`Connector::connect`](crate::Connector::connect) call
    /// receives the full [`XdsEndpoint`](crate::XdsEndpoint) — the primary
    /// address, the gRFC A61 additional addresses, and `Endpoint.hostname` —
    /// so the connector chooses what to dial.
    ///
    /// To change only the dial target, wrap the built-in
    /// [`GrpcMakeConnector`](crate::GrpcMakeConnector): it keeps the cluster's
    /// gRFC A29 TLS and the default connection settings. To build the
    /// connection from scratch instead, the [`ClusterConfig`](crate::ClusterConfig)
    /// handed to the connector exposes the cluster's TLS settings via its
    /// `tls()` accessor (under a TLS feature).
    ///
    /// ```rust,no_run
    /// use std::sync::Arc;
    ///
    /// use tonic::transport::Channel;
    /// use tonic_xds::{
    ///     BoxFuture, ClusterConfig, Connector, EndpointAddress, EndpointChannel,
    ///     GrpcMakeConnector, MakeConnector, XdsChannelBuilder, XdsChannelConfig,
    ///     XdsEndpoint, XdsUri,
    /// };
    ///
    /// type SharedConnector = Arc<dyn Connector<Service = EndpointChannel<Channel>> + Send + Sync>;
    ///
    /// /// Dials `Endpoint.hostname`, on the primary address's port, when the
    /// /// control plane sets one.
    /// struct HostnameConnector(SharedConnector);
    ///
    /// impl Connector for HostnameConnector {
    ///     type Service = EndpointChannel<Channel>;
    ///
    ///     fn connect(&self, endpoint: &XdsEndpoint) -> BoxFuture<Self::Service> {
    ///         match endpoint.hostname() {
    ///             Some(host) => {
    ///                 let port = endpoint.address().port();
    ///                 self.0.connect(&EndpointAddress::new(host, port).into())
    ///             }
    ///             None => self.0.connect(endpoint),
    ///         }
    ///     }
    /// }
    ///
    /// struct HostnameMakeConnector(GrpcMakeConnector);
    ///
    /// impl MakeConnector for HostnameMakeConnector {
    ///     type Service = EndpointChannel<Channel>;
    ///
    ///     fn make_connector(
    ///         &self,
    ///         cluster: ClusterConfig<'_>,
    ///     ) -> Result<SharedConnector, tower::BoxError> {
    ///         Ok(Arc::new(HostnameConnector(self.0.make_connector(cluster)?)))
    ///     }
    /// }
    ///
    /// let target = XdsUri::parse("xds:///myservice:50051").unwrap();
    /// let channel = XdsChannelBuilder::new(XdsChannelConfig::new(target))
    ///     .build_grpc_channel_with_connector(HostnameMakeConnector(GrpcMakeConnector::new()))
    ///     .unwrap();
    /// ```
    pub fn build_grpc_channel_with_connector<MC>(
        &self,
        make_connector: MC,
    ) -> Result<XdsChannelGrpc, BuildError>
    where
        MC: MakeConnector,
        MC::Service: Service<
                Request<TonicBody>,
                Response = Response<TonicBody>,
                Error: Into<BoxError>,
                Future: Send + 'static,
            > + Load<Metric: Debug + PartialOrd>,
    {
        let parts = self.build_xds_parts()?;
        Ok(self.build_grpc_channel_from_runtime_with(parts, make_connector))
    }

    /// Builds a transport-generic xDS channel using a custom connector factory.
    ///
    /// Generalizes [`build_grpc_channel`](Self::build_grpc_channel) to any
    /// transport: routing, retry, and load balancing are wired identically to
    /// the gRPC channel, but endpoint connections are produced by the supplied
    /// [`MakeConnector`]. The returned channel is a
    /// `Service<Request<B>, Response = Response<ResBody>>`.
    ///
    /// The connector's endpoint service consumes `Request<SharedBody<B>>` — the
    /// retry-buffered request body — so failed attempts can be replayed. As
    /// [`SharedBody<B>`] implements [`http_body::Body`], a hyper/HTTP-based
    /// endpoint can forward it directly.
    ///
    /// # TLS
    ///
    /// The [`ClusterConfig`](crate::ClusterConfig) handed to the connector
    /// exposes the cluster's parsed TLS settings via its `tls()` accessor
    /// (under a TLS feature). A custom connector uses the returned
    /// `ClusterTlsConfig` to build a gRFC-A29-conformant verifier and resolve
    /// the optional mTLS identity — the same path the built-in gRPC connector
    /// takes — without depending on crate-internal registry or matcher types.
    ///
    /// # Retry semantics
    ///
    /// Per-route retry policies are compiled by the [`RetryClassifierFactory`]
    /// set via
    /// [`with_retry_classifier_factory`](Self::with_retry_classifier_factory).
    /// The default gRPC factory only produces status-code retries for gRPC
    /// responses, so a non-gRPC transport supplies its own factory to interpret
    /// `retry_on` (e.g. `5xx`, `gateway-error`) for that transport. Without a
    /// custom factory only connection-error retries take effect.
    ///
    /// # Outlier detection
    ///
    /// With [`LbBackend::XdsLb`], endpoint health is judged by a
    /// plain-HTTP classifier — `5xx` counts as a failure and `4xx` is ignored,
    /// since a client error reflects the request rather than upstream health.
    ///
    /// # Timeouts
    ///
    /// The xDS max stream duration (gRFC A31) bounds each call, counted from
    /// when it enters the channel, through the wait for a route config and any
    /// retries, until response headers arrive; the response body is not
    /// bounded, and a `grpc-timeout` request header is neither honored nor
    /// rewritten. An expired call fails with a `DEADLINE_EXCEEDED`
    /// [`tonic::Status`] error.
    ///
    /// # Circuit breaking
    ///
    /// CDS `max_requests` limits (gRFC A32) are enforced only by
    /// [`build_grpc_channel`](Self::build_grpc_channel) and
    /// [`build_grpc_channel_with_connector`](Self::build_grpc_channel_with_connector);
    /// a transport-generic channel does not limit in-flight requests.
    ///
    /// # Pre-LB interceptor
    ///
    /// A [pre-LB interceptor](Self::with_pre_lb_interceptor) is gRPC-only;
    /// with one set, this fails with
    /// [`BuildError::PreLbInterceptorRequiresGrpc`].
    pub fn build_transport_channel<MC, B, ResBody>(
        &self,
        make_connector: MC,
    ) -> Result<XdsTransportChannel<B, ResBody>, BuildError>
    where
        MC: MakeConnector,
        MC::Service: Service<
                Request<SharedBody<B>>,
                Response = Response<ResBody>,
                Error: Into<BoxError>,
                Future: Send + 'static,
            > + Load<Metric: Debug + PartialOrd>,
        B: Body + Unpin + Send + 'static,
        B::Data: Clone + Send + Sync,
        B::Error: Clone + Send + Sync,
        ResBody: Send + 'static,
    {
        if self.pre_lb.is_some() {
            return Err(BuildError::PreLbInterceptorRequiresGrpc);
        }
        let parts = self.build_xds_parts()?;
        Ok(self.build_channel::<MC, B, SharedBody<B>, ResBody, _>(
            parts,
            make_connector,
            |req: Request<SharedBody<B>>| req,
            Arc::new(RetrySharedConfig::connection_default()),
            DeadlinePolicy::headers_only(),
            Arc::new(HttpOutcomeClassifier),
            None,
        ))
    }

    /// Channel-level authority used as the routing key for matching against
    /// `VirtualHost.domains` in RDS.
    fn authority(&self) -> Arc<str> {
        Arc::from(self.config.target_uri.target.as_str())
    }
}

/// The connector factory behind gRPC channels: `make_connector` (the built-in
/// [`GrpcMakeConnector`] or a caller's own) with gRFC A32 circuit breaking on
/// every endpoint, for either load-balancer backend.
fn grpc_make_connector<MC>(
    make_connector: MC,
    circuit_breakers: ClusterCircuitBreakerRegistry,
) -> CircuitBreakingMakeConnector<MC> {
    CircuitBreakingMakeConnector::new(make_connector, circuit_breakers)
}

/// The per-cluster load-balancer implementations.
///
/// Select one with
/// [`XdsChannelBuilder::with_lb_backend`](XdsChannelBuilder::with_lb_backend);
/// the default is [`TowerP2c`](Self::TowerP2c).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum LbBackend {
    /// Tower's power-of-two-choices `Balance` over already-connected endpoints.
    #[default]
    TowerP2c,
    /// This crate's own balancer, which owns the endpoint connection lifecycle
    /// and so can eject outliers and run pluggable pickers.
    ///
    /// Still maturing: outlier detection is compiled in but left disabled, and
    /// only the power-of-two-choices picker is selected, so the two backends
    /// behave the same today.
    XdsLb,
}

impl LbBackend {
    /// Builds the per-cluster load balancers for the channel stack.
    ///
    /// `outcome_classifier` only matters to [`XdsLb`](Self::XdsLb), which is
    /// the arm that does outlier detection.
    fn cluster_factory<MC, ReqBody, ResBody>(
        self,
        make_connector: MC,
        #[cfg(feature = "_tls-any")] cert_registry: Arc<CertProviderRegistry>,
        outcome_classifier: Arc<dyn OutcomeClassifier>,
    ) -> Arc<dyn ClusterChannelFactory<Request<ReqBody>, Response<ResBody>>>
    where
        MC: MakeConnector,
        MC::Service: Service<
                Request<ReqBody>,
                Response = Response<ResBody>,
                Error: Into<BoxError>,
                Future: Send + 'static,
            > + Load<Metric: Debug + PartialOrd>,
        ReqBody: Send + 'static,
        ResBody: Send + 'static,
    {
        match self {
            Self::TowerP2c => {
                let discovery: Arc<dyn ClusterDiscovery<EndpointAddress, MC::Service>> =
                    Arc::new(XdsClusterDiscovery::new(
                        make_connector,
                        #[cfg(feature = "_tls-any")]
                        cert_registry,
                    ));
                Arc::new(TowerP2cClusterChannelFactory::new(discovery))
            }
            Self::XdsLb => Arc::new(XdsLbClusterChannelFactory::new(
                make_connector,
                outcome_classifier,
                #[cfg(feature = "_tls-any")]
                cert_registry,
            )),
        }
    }
}

/// Endpoint-request adapter for the gRPC channel: advertises the call's
/// remaining deadline in `grpc-timeout`, then rewraps the buffered body as
/// [`TonicBody`].
fn grpc_endpoint_request(mut req: Request<SharedBody<TonicBody>>) -> Request<TonicBody> {
    set_grpc_timeout_header(&mut req);
    req.map(TonicBody::new)
}

#[cfg(test)]
pub(crate) use test_backends::{GrpcClusterChannelFactory, LB_BACKENDS};

/// Test-only helpers for exercising both load-balancer backends.
///
/// Production selects one via [`LbBackend::SELECTED`], so a single build only
/// ever runs that arm. Both are always compiled, though, so tests pick
/// explicitly and cover both in one run — going through the same
/// [`LbBackend::cluster_factory`] production uses.
#[cfg(test)]
mod test_backends {
    use super::*;
    use tonic::body::Body as TonicBody;

    /// The gRPC specialization of [`ClusterChannelFactory`].
    pub(crate) type GrpcClusterChannelFactory =
        Arc<dyn ClusterChannelFactory<Request<TonicBody>, Response<TonicBody>>>;

    pub(crate) const LB_BACKENDS: [LbBackend; 2] = [LbBackend::TowerP2c, LbBackend::XdsLb];

    impl LbBackend {
        /// This backend's gRPC cluster-channel factory, wired as production
        /// wires it. Circuit-breaker counters are private to the factory so
        /// concurrent tests cannot exhaust each other's limits.
        pub(crate) fn grpc_factory(
            self,
            #[cfg(feature = "_tls-any")] cert_registry: Arc<CertProviderRegistry>,
        ) -> GrpcClusterChannelFactory {
            self.cluster_factory::<_, TonicBody, TonicBody>(
                grpc_make_connector(
                    GrpcMakeConnector::new(),
                    ClusterCircuitBreakerRegistry::new_for_test(),
                ),
                #[cfg(feature = "_tls-any")]
                cert_registry,
                Arc::new(GrpcOutcomeClassifier),
            )
        }

        /// An empty cert-provider registry, for the plaintext paths tests use.
        #[cfg(feature = "_tls-any")]
        pub(crate) fn empty_cert_registry() -> Arc<CertProviderRegistry> {
            Arc::new(
                CertProviderRegistry::from_bootstrap(&Default::default(), Default::default())
                    .unwrap(),
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{XdsChannelBuilder, XdsChannelConfig};
    use crate::XdsUri;
    use crate::client::channel::XdsChannelGrpc;
    use crate::client::channel::{GrpcClusterChannelFactory, LB_BACKENDS, LbBackend};
    use crate::client::cluster::{
        ClusterChannel, ClusterChannelFactory, ClusterRef, ConnectSignal,
    };
    use crate::client::deadline::DeadlinePolicy;
    use crate::client::endpoint::EndpointAddress;
    use crate::client::endpoint::EndpointChannel;
    use crate::client::pool::XdsClientPool;
    use crate::xds::bootstrap::BootstrapConfig;

    fn test_config() -> XdsChannelConfig {
        XdsChannelConfig::new(XdsUri::parse("xds:///test-service").unwrap())
    }
    use crate::client::lb::{BoxDiscover, ClusterDiscovery, TowerP2cClusterChannelFactory};
    use crate::client::retry::RetrySharedConfig;
    use crate::client::route::PreRouteInterceptor;
    use crate::client::route::RouteDecision;
    use crate::client::route::RouteInput;
    use crate::client::route::Router;
    use crate::common::async_util::BoxFuture;
    use crate::testutil::grpc::GreeterClient;
    use crate::testutil::grpc::HelloRequest;
    use crate::testutil::grpc::TestServer;
    use crate::xds::cache::{
        ClusterError, ClusterSnapshot, ClusterWatches, XdsCache, XdsConfig, XdsConfigError,
    };
    use crate::xds::resource::EndpointsResource;
    use crate::xds::resource::circuit_breaking::CircuitBreakingConfig;
    use crate::xds::resource::route_config::RouteConfigResource;
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};
    use std::task::{Context, Poll};
    use tokio::sync::{mpsc, oneshot, watch};
    use tonic::body::Body as TonicBody;
    use tonic::transport::Channel;
    use tower::BoxError;
    use tower::discover::Change;

    impl super::XdsChannelBuilder {
        /// Builds an `XdsChannelGrpc` from the given router, cluster discovery, retry
        /// config, and optional pre-route interceptor. The router's decisions get a
        /// P2C client over `discovery` for each cluster (see [`LazyClusters`]).
        pub(crate) fn build_grpc_channel_from_parts(
            &self,
            router: Arc<dyn Router>,
            discovery: Arc<dyn ClusterDiscovery<EndpointAddress, EndpointChannel<Channel>>>,
            retry: Arc<RetrySharedConfig>,
            interceptor: Option<Arc<dyn PreRouteInterceptor>>,
        ) -> XdsChannelGrpc {
            let factory: GrpcClusterChannelFactory =
                Arc::new(TowerP2cClusterChannelFactory::new(discovery));
            let connect = ConnectSignal::default();
            let router = LazyClusters::wrap(router, {
                let connect = connect.clone();
                move |name| {
                    let watches = ClusterWatches::closed();
                    ClusterRef::from_channel(name, factory.make(name, watches, connect.clone()))
                }
            });
            self.build_grpc_channel_from_router(
                router,
                connect,
                Arc::new(XdsCache::new()),
                retry,
                interceptor,
            )
        }

        /// Builds an `XdsChannelGrpc` that sends each request to the cluster
        /// client its `router` attaches to the routing decision. `connect` and
        /// `cache` are the ones `router` was built with.
        pub(crate) fn build_grpc_channel_from_router(
            &self,
            router: Arc<dyn Router>,
            connect: ConnectSignal,
            cache: Arc<XdsCache>,
            retry: Arc<RetrySharedConfig>,
            interceptor: Option<Arc<dyn PreRouteInterceptor>>,
        ) -> XdsChannelGrpc {
            use crate::client::retry::RetryLayer;
            use crate::client::route::XdsRoutingLayer;
            use tonic::body::Body as TonicBody;

            let routing_layer = XdsRoutingLayer::new(
                router,
                interceptor,
                self.authority(),
                DeadlinePolicy::grpc(),
            );
            let retry_layer = RetryLayer::new(retry);
            self.assemble_channel_stack::<TonicBody, TonicBody, TonicBody, _>(
                routing_layer,
                retry_layer,
                super::grpc_endpoint_request,
                None,
                connect,
                cache,
                None,
            )
        }
    }

    /// Gives decisions from a router that provisions no cluster clients (the
    /// mock routers below) a client for their cluster, built when a cluster is
    /// first routed to and kept for the adapter's lifetime.
    struct LazyClusters<F> {
        router: Arc<dyn Router>,
        provision: F,
        clusters: Mutex<HashMap<String, ClusterRef>>,
    }

    impl<F> LazyClusters<F>
    where
        F: Fn(&str) -> ClusterRef + Send + Sync + 'static,
    {
        fn wrap(router: Arc<dyn Router>, provision: F) -> Arc<dyn Router> {
            Arc::new(Self {
                router,
                provision,
                clusters: Mutex::default(),
            })
        }
    }

    impl<F> Router for LazyClusters<F>
    where
        F: Fn(&str) -> ClusterRef + Send + Sync + 'static,
    {
        fn acquire(&self) -> crate::client::route::AcquiredConfig {
            self.router.acquire()
        }

        fn route(
            &self,
            input: &RouteInput<'_>,
            config: &crate::client::route::RoutingSnapshot,
        ) -> Result<RouteDecision, crate::xds::routing::RoutingError> {
            let mut decision = self.router.route(input, config)?;
            if decision.cluster_ref.is_none() {
                let mut clusters = self.clusters.lock().unwrap();
                let cluster = clusters
                    .entry(decision.cluster.clone())
                    .or_insert_with_key(|name| (self.provision)(name));
                decision.cluster_ref = Some(Ok(cluster.clone()));
            }
            Ok(decision)
        }
    }

    /// Builds the cluster-channel factory for `backend`.
    fn grpc_cluster_factory(backend: LbBackend) -> GrpcClusterChannelFactory {
        backend.grpc_factory(
            #[cfg(feature = "_tls-any")]
            LbBackend::empty_cert_registry(),
        )
    }

    /// Sets up multiple gRPC test servers and returns their addresses, clients and shutdown handles.
    async fn setup_grpc_servers(
        count: usize,
    ) -> (Vec<String>, Vec<crate::testutil::grpc::TestServer>) {
        use crate::testutil::grpc::spawn_greeter_server;

        let mut servers = Vec::new();
        let mut server_addrs = Vec::new();

        for i in 0..count {
            let server_name = format!("server-{i}");
            let server = spawn_greeter_server(&server_name, None, None)
                .await
                .expect("Failed to spawn gRPC server");

            server_addrs.push(server.addr.to_string());
            servers.push(server);
        }

        (server_addrs, servers)
    }

    /// A mock XdsManager that provides pre-configured endpoints for testing.
    struct MockXdsManager {
        endpoints: Vec<(EndpointAddress, Channel)>,
    }

    impl MockXdsManager {
        /// Creates a new MockXdsManager from test servers.
        fn from_test_servers(servers: &[TestServer]) -> Self {
            let endpoints = servers
                .iter()
                .map(|s| {
                    let addr = EndpointAddress::from(s.addr);
                    (addr, s.channel.clone())
                })
                .collect();
            Self { endpoints }
        }
    }

    impl Router for MockXdsManager {
        fn acquire(&self) -> crate::client::route::AcquiredConfig {
            crate::client::route::AcquiredConfig::Ready(Arc::new(Default::default()))
        }

        fn route(
            &self,
            _input: &RouteInput<'_>,
            _config: &crate::client::route::RoutingSnapshot,
        ) -> Result<RouteDecision, crate::xds::routing::RoutingError> {
            Ok(RouteDecision {
                cluster: "test-cluster".to_string(),
                request_hash: None,
                retry_config: None,
                max_stream_duration: None,
                cluster_ref: None,
                cluster_cds: None,
            })
        }
    }

    impl ClusterDiscovery<EndpointAddress, EndpointChannel<Channel>> for MockXdsManager {
        fn discover_cluster(
            &self,
            _cluster_name: &str,
            _watches: ClusterWatches,
        ) -> BoxDiscover<EndpointAddress, EndpointChannel<Channel>> {
            let endpoints = self.endpoints.clone();
            let (tx, rx) = mpsc::channel(16);

            tokio::spawn(async move {
                for (addr, channel) in endpoints {
                    let endpoint_channel = EndpointChannel::new(channel);
                    let change = Change::Insert(addr, endpoint_channel);
                    tx.send(Ok(change)).await.expect("Failed to send SD change");
                }
            });

            Box::pin(tokio_stream::wrappers::ReceiverStream::new(rx))
        }
    }

    /// Sends multiple gRPC requests using the provided client and returns statistics about the requests.
    async fn send_grpc_requests(
        mut grpc_client: crate::testutil::grpc::GreeterClient<XdsChannelGrpc>,
        num_requests: usize,
    ) -> (
        usize,
        std::collections::HashMap<String, usize>,
        std::collections::HashMap<String, usize>,
    ) {
        let mut successful_requests = 0;
        let mut error_types = std::collections::HashMap::new();
        let mut server_counts = std::collections::HashMap::new();

        for i in 0..num_requests {
            let request_timeout = tokio::time::Duration::from_secs(3);
            let request_future = grpc_client.say_hello(HelloRequest {
                name: format!("test-request-{i}"),
            });

            match tokio::time::timeout(request_timeout, request_future).await {
                Ok(Ok(response)) => {
                    successful_requests += 1;
                    // Extract server name from response message (format: "server-X: test-request-Y")
                    let message = response.into_inner().message;
                    if let Some(server_name) = message.split(':').next() {
                        *server_counts.entry(server_name.to_string()).or_insert(0) += 1;
                    }
                }
                Ok(Err(e)) => {
                    let error_type = format!("{e:?}").chars().take(80).collect::<String>();
                    *error_types.entry(error_type).or_insert(0) += 1;
                }
                Err(_) => {
                    *error_types.entry("Timeout".to_string()).or_insert(0) += 1;
                    if error_types.get("Timeout").unwrap_or(&0) > &2 {
                        break;
                    }
                }
            }
        }

        (successful_requests, error_types, server_counts)
    }

    #[tokio::test]
    /// Tests the `XdsChannelGrpc` with a power-of-two-choices load balancer.
    async fn test_xds_channel_grpc_with_p2c_lb() {
        let num_requests = 1000;
        let num_servers = 5;
        let (_, servers) = setup_grpc_servers(num_servers).await;

        // Create a mock XdsManager with the test servers
        let xds_manager = Arc::new(MockXdsManager::from_test_servers(&servers));

        let xds_channel_builder = XdsChannelBuilder::new(test_config());
        let xds_channel = xds_channel_builder.build_grpc_channel_from_parts(
            xds_manager.clone(),
            xds_manager.clone(),
            Arc::new(RetrySharedConfig::grpc_default()),
            None,
        );

        let client = GreeterClient::new(xds_channel);

        let (successful_requests, error_types, server_counts) =
            send_grpc_requests(client, num_requests).await;

        println!("Successful requests: {successful_requests}");
        println!("Error types: {error_types:?}");
        println!("Per-server call counts: {server_counts:?}");

        assert_eq!(
            successful_requests, num_requests,
            "Expected 100% success rate. Got {successful_requests} successful out of {num_requests} requests. Errors: {error_types:?}",
        );

        assert!(
            error_types.is_empty(),
            "Expected no errors but got: {error_types:?}",
        );

        let actual_server_count = server_counts.len();
        assert_eq!(
            actual_server_count, num_servers,
            "Expected all {num_servers} servers to receive requests, but only {actual_server_count} servers received traffic. Server counts: {server_counts:?}",
        );

        let expected_per_server = num_requests / num_servers;
        let min_requests_per_server = (expected_per_server as f64 / 1.5) as usize;
        let max_requests_per_server = (expected_per_server as f64 * 1.5) as usize;

        for (server_name, count) in &server_counts {
            assert!(
                *count >= min_requests_per_server,
                "Server {server_name} received only {count} requests, expected at least {min_requests_per_server} (expected ~{expected_per_server} per server with 1.5x variance)",
            );
            assert!(
                *count <= max_requests_per_server,
                "Server {server_name} received {count} requests, expected at most {max_requests_per_server} (expected ~{expected_per_server} per server with 1.5x variance)",
            );
        }

        let total_server_requests: usize = server_counts.values().sum();
        assert_eq!(
            total_server_requests, successful_requests,
            "Total server requests ({total_server_requests}) should equal successful requests ({successful_requests}). Server counts: {server_counts:?}",
        );

        for server in servers {
            let _ = server.shutdown.send(());
            let _ = server.handle.await;
        }
    }

    #[tokio::test]
    async fn test_retry_once_on_unavailable() {
        use crate::client::retry::{GrpcRetryClassifier, RetryConfig};
        use crate::testutil::grpc::spawn_fail_first_n_server;

        // Server fails the first request with UNAVAILABLE, succeeds on retry.
        let server = spawn_fail_first_n_server("retry-server", 1)
            .await
            .expect("Failed to spawn server");

        let servers = vec![server];
        let xds_manager = Arc::new(MockXdsManager::from_test_servers(&servers));

        let retry = Arc::new(RetrySharedConfig::new(
            RetryConfig::new().num_retries(1),
            Arc::new(GrpcRetryClassifier::new(vec![tonic::Code::Unavailable])),
        ));

        let xds_channel = XdsChannelBuilder::new(test_config()).build_grpc_channel_from_parts(
            xds_manager.clone(),
            xds_manager.clone(),
            retry,
            None,
        );

        let mut client = GreeterClient::new(xds_channel);

        let response = client
            .say_hello(HelloRequest {
                name: "retry-test".to_string(),
            })
            .await
            .expect("request should succeed after retry");

        assert_eq!(response.into_inner().message, "retry-server: retry-test");
    }

    /// Helper: creates a minimal plaintext `ClusterResource` for tests that
    /// drive `XdsClusterDiscovery`. The cluster watch in `discover_cluster`
    /// blocks until a cluster is in the cache.
    fn make_test_cluster(cluster_name: &str) -> Arc<crate::xds::resource::ClusterResource> {
        make_test_cluster_with_circuit_breaking(cluster_name, CircuitBreakingConfig::default())
    }

    fn make_test_cluster_with_circuit_breaking(
        cluster_name: &str,
        circuit_breaking: CircuitBreakingConfig,
    ) -> Arc<crate::xds::resource::ClusterResource> {
        use crate::xds::resource::cluster::{ClusterResource, LbPolicy};
        Arc::new(ClusterResource {
            name: cluster_name.to_string(),
            eds_service_name: None,
            lb_policy: LbPolicy::RoundRobin,
            security: None,
            circuit_breaking,
            outlier_detection: Default::default(),
        })
    }

    /// Helper: creates a `RouteConfigResource` that routes all traffic to the given cluster.
    fn make_test_route_config(cluster_name: &str) -> Arc<RouteConfigResource> {
        use crate::xds::resource::route_config::*;

        Arc::new(RouteConfigResource {
            name: "test-route".to_string(),
            virtual_hosts: vec![VirtualHostConfig {
                name: "default".to_string(),
                domains: vec!["*".to_string()],
                routes: vec![RouteConfig {
                    match_criteria: RouteConfigMatch {
                        path_specifier: PathSpecifierConfig::Prefix(String::new()),
                        headers: vec![],
                        case_sensitive: false,
                        match_fraction: None,
                    },
                    action: RouteConfigAction::Cluster(cluster_name.to_string()),
                    retry_config: None,
                    max_stream_duration: None,
                }],
            }],
            metadata: Default::default(),
        })
    }

    /// Helper: [`make_test_route_config`] with a policy that retries
    /// `UNAVAILABLE` once.
    fn make_retrying_route_config(cluster_name: &str) -> Arc<RouteConfigResource> {
        use crate::xds::resource::route_config::RouteRetryConfig;

        let mut route_config = Arc::unwrap_or_clone(make_test_route_config(cluster_name));
        route_config.virtual_hosts[0].routes[0].retry_config = Some(Arc::new(RouteRetryConfig {
            retry_on: "unavailable".to_string(),
            num_retries: Some(1),
            base_interval: None,
            max_interval: None,
        }));
        Arc::new(route_config)
    }

    /// Helper: creates an `EndpointsResource` from test server addresses.
    fn make_test_endpoints(cluster_name: &str, servers: &[TestServer]) -> Arc<EndpointsResource> {
        use crate::xds::resource::endpoints::{HealthStatus, LocalityEndpoints, ResolvedEndpoint};

        Arc::new(EndpointsResource {
            cluster_name: cluster_name.to_string(),
            localities: vec![LocalityEndpoints {
                locality: None,
                endpoints: servers
                    .iter()
                    .map(|s| ResolvedEndpoint {
                        endpoint: Arc::new(EndpointAddress::from(s.addr).into()),
                        health_status: HealthStatus::Healthy,
                        load_balancing_weight: 1,
                    })
                    .collect(),
                load_balancing_weight: 100,
                priority: 0,
            }],
        })
    }

    /// Publishes a single-cluster `XdsConfig` snapshot routing all traffic to
    /// `cluster_name`.
    fn publish_single_cluster_config(
        cache: &XdsCache,
        cluster_name: &str,
        cluster: Arc<crate::xds::resource::ClusterResource>,
        endpoints: Arc<EndpointsResource>,
    ) {
        cache.publish(Arc::new(XdsConfig {
            route_config: make_test_route_config(cluster_name),
            virtual_host_index: 0,
            clusters: HashMap::from([(
                cluster_name.to_string(),
                Ok(ClusterSnapshot {
                    cluster,
                    endpoints: Some(endpoints),
                    resolution_note: None,
                }),
            )]),
        }));
    }

    /// Builds an XdsChannelGrpc using a real XdsRouter over the given cache,
    /// load-balanced by `backend`.
    fn build_xds_channel_from_cache(cache: &Arc<XdsCache>, backend: LbBackend) -> XdsChannelGrpc {
        build_xds_channel_from_factory(cache, grpc_cluster_factory(backend))
    }

    /// Builds an XdsChannelGrpc using a real XdsRouter over the given cache,
    /// whose cluster channels `factory` builds.
    fn build_xds_channel_from_factory(
        cache: &Arc<XdsCache>,
        factory: GrpcClusterChannelFactory,
    ) -> XdsChannelGrpc {
        use crate::client::retry::GrpcRetryClassifierFactory;
        use crate::xds::routing::{DEFAULT_READY_TIMEOUT, XdsRouter};

        let connect = ConnectSignal::default();
        let router = XdsRouter::new(
            cache,
            Arc::new(GrpcRetryClassifierFactory),
            Some(DEFAULT_READY_TIMEOUT),
            false,
            {
                let connect = connect.clone();
                move |name, watches| {
                    ClusterRef::from_channel(name, factory.make(name, watches, connect.clone()))
                }
            },
        );
        XdsChannelBuilder::new(test_config()).build_grpc_channel_from_router(
            Arc::new(router),
            connect,
            Arc::clone(cache),
            Arc::new(RetrySharedConfig::grpc_default()),
            None,
        )
    }

    /// Tests the full xDS stack (XdsRouter + cluster discovery) with a
    /// pre-populated cache, validating that requests are routed and
    /// load-balanced across real backend servers.
    #[tokio::test]
    async fn test_xds_channel_with_real_router_and_discovery() {
        for backend in LB_BACKENDS {
            routes_and_balances_across_servers(backend).await;
        }
    }

    async fn routes_and_balances_across_servers(backend: LbBackend) {
        let num_servers = 3;
        let num_requests = 300;
        let cluster_name = "test-cluster";
        let (_, servers) = setup_grpc_servers(num_servers).await;

        let cache = Arc::new(XdsCache::new());
        publish_single_cluster_config(
            &cache,
            cluster_name,
            make_test_cluster(cluster_name),
            make_test_endpoints(cluster_name, &servers),
        );

        let channel = build_xds_channel_from_cache(&cache, backend);
        let client = GreeterClient::new(channel);

        let (successful, error_types, server_counts) =
            send_grpc_requests(client, num_requests).await;

        assert_eq!(
            successful, num_requests,
            "{backend:?}: expected 100% success rate. Errors: {error_types:?}",
        );
        assert_eq!(
            server_counts.len(),
            num_servers,
            "{backend:?}: expected all {num_servers} servers to receive traffic. \
             Counts: {server_counts:?}",
        );

        for server in servers {
            let _ = server.shutdown.send(());
            let _ = server.handle.await;
        }
    }

    /// Tests that endpoint changes are picked up dynamically while the channel
    /// is serving requests.
    #[tokio::test]
    async fn test_xds_channel_handles_dynamic_endpoint_updates() {
        for backend in LB_BACKENDS {
            picks_up_dynamic_endpoint_updates(backend).await;
        }
    }

    async fn picks_up_dynamic_endpoint_updates(backend: LbBackend) {
        let cluster_name = "test-cluster";
        let (_, servers) = setup_grpc_servers(2).await;

        let cache = Arc::new(XdsCache::new());
        let cluster = make_test_cluster(cluster_name);
        // Start with only the first server.
        publish_single_cluster_config(
            &cache,
            cluster_name,
            cluster.clone(),
            make_test_endpoints(cluster_name, &servers[..1]),
        );

        let channel = build_xds_channel_from_cache(&cache, backend);
        let client = GreeterClient::new(channel.clone());

        // Phase 1: all traffic goes to server-0.
        let (successful, _, server_counts) = send_grpc_requests(client, 50).await;
        assert_eq!(successful, 50, "{backend:?}");
        assert_eq!(
            server_counts.len(),
            1,
            "{backend:?}: only 1 server should receive traffic before update. \
             Counts: {server_counts:?}",
        );

        // Add second server.
        publish_single_cluster_config(
            &cache,
            cluster_name,
            cluster,
            make_test_endpoints(cluster_name, &servers),
        );
        // Give the endpoint diff loop time to process the update.
        tokio::time::sleep(tokio::time::Duration::from_millis(50)).await;

        // Phase 2: traffic should go to both servers.
        let client2 = GreeterClient::new(channel);
        let (successful, _, server_counts) = send_grpc_requests(client2, 200).await;
        assert_eq!(successful, 200, "{backend:?}");
        assert_eq!(
            server_counts.len(),
            2,
            "{backend:?}: both servers should receive traffic after update. \
             Counts: {server_counts:?}",
        );

        for server in servers {
            let _ = server.shutdown.send(());
            let _ = server.handle.await;
        }
    }

    fn assert_circuit_breaker_drop(status: &tonic::Status, max_requests: u32) {
        assert_eq!(status.code(), tonic::Code::Unavailable, "{status:?}");
        assert!(
            status
                .message()
                .contains(&format!("max_requests limit {max_requests}")),
            "expected a local circuit-breaker drop, got {status:?}",
        );
    }

    async fn shutdown(servers: Vec<TestServer>) {
        for server in servers {
            let _ = server.shutdown.send(());
            let _ = server.handle.await;
        }
    }

    #[tokio::test]
    async fn test_dropping_xds_channel_releases_cache() {
        for backend in LB_BACKENDS {
            releases_cache_on_drop(backend).await;
        }
    }

    async fn releases_cache_on_drop(backend: LbBackend) {
        use crate::client::endpoint::{ClusterConfig, Connector, MakeConnector, XdsEndpoint};

        /// Wraps the production gRPC connector factory with a shared token so
        /// tests can observe when the router and all per-cluster CDS/EDS/LB
        /// background tasks have released their connector state.
        struct TrackedMakeConnector<MC>(MC, Arc<()>);
        struct TrackedConnector<S>(
            Arc<dyn Connector<Service = S> + Send + Sync>,
            #[allow(dead_code)] Arc<()>,
        );

        impl<S> Connector for TrackedConnector<S> {
            type Service = S;
            fn connect(&self, endpoint: &XdsEndpoint) -> BoxFuture<Self::Service> {
                self.0.connect(endpoint)
            }
        }

        impl<MC: MakeConnector> MakeConnector for TrackedMakeConnector<MC> {
            type Service = MC::Service;
            fn make_connector(
                &self,
                cluster: ClusterConfig<'_>,
            ) -> Result<Arc<dyn Connector<Service = Self::Service> + Send + Sync>, BoxError>
            {
                Ok(Arc::new(TrackedConnector(
                    self.0.make_connector(cluster)?,
                    self.1.clone(),
                )))
            }
        }

        let cluster_name = "test-cluster";
        let (_, servers) = setup_grpc_servers(1).await;
        let cache = Arc::new(XdsCache::new());
        publish_single_cluster_config(
            &cache,
            cluster_name,
            make_test_cluster(cluster_name),
            make_test_endpoints(cluster_name, &servers),
        );

        let token = Arc::new(());
        let weak_token = Arc::downgrade(&token);
        let factory = backend.cluster_factory::<_, TonicBody, TonicBody>(
            TrackedMakeConnector(
                super::grpc_make_connector(
                    crate::GrpcMakeConnector::new(),
                    super::ClusterCircuitBreakerRegistry::new_for_test(),
                ),
                token,
            ),
            #[cfg(feature = "_tls-any")]
            LbBackend::empty_cert_registry(),
            Arc::new(super::GrpcOutcomeClassifier),
        );

        let channel = build_xds_channel_from_factory(&cache, factory);
        let (successful, error_types, _) =
            send_grpc_requests(GreeterClient::new(channel.clone()), 5).await;
        assert_eq!(successful, 5, "{backend:?}: {error_types:?}");
        assert!(weak_token.strong_count() > 0);

        // Dropping the channel while `cache` stays alive must stop the router
        // watch task and every per-cluster CDS/EDS/LB background task.
        drop(channel);
        let tasks_stopped = tokio::time::timeout(tokio::time::Duration::from_secs(1), async {
            while weak_token.strong_count() > 0 {
                tokio::time::sleep(tokio::time::Duration::from_millis(5)).await;
            }
        })
        .await;
        assert!(
            tasks_stopped.is_ok(),
            "{backend:?}: router or cluster tasks outlived the channel",
        );

        let weak_cache = Arc::downgrade(&cache);
        drop(cache);
        assert_eq!(
            weak_cache.strong_count(),
            0,
            "{backend:?}: cache retained outside XdsResourceManager",
        );

        shutdown(servers).await;
    }

    /// Once activated by `connect()` or a first request, a channel's balancers
    /// connect every endpoint its config view lists, including ones published
    /// later or for a cluster recovering from an EDS failure, without waiting
    /// for traffic.
    #[tokio::test]
    async fn test_xds_channel_connects_ahead_of_traffic() {
        for by_request in [false, true] {
            connects_ahead_of_traffic(by_request).await;
        }
    }

    async fn connects_ahead_of_traffic(by_request: bool) {
        use crate::client::endpoint::{ClusterConfig, Connector, MakeConnector, XdsEndpoint};
        use crate::xds::cache::{CacheWatch, XdsConfigResult};
        use std::collections::HashSet;

        type Connects = mpsc::UnboundedSender<EndpointAddress>;

        /// Reports every endpoint its connectors are asked to connect.
        struct RecordingMakeConnector<MC>(MC, Connects);
        struct RecordingConnector<S>(Arc<dyn Connector<Service = S> + Send + Sync>, Connects);

        impl<S> Connector for RecordingConnector<S> {
            type Service = S;
            fn connect(&self, endpoint: &XdsEndpoint) -> BoxFuture<Self::Service> {
                let _ = self.1.send(endpoint.address().clone());
                self.0.connect(endpoint)
            }
        }

        impl<MC: MakeConnector> MakeConnector for RecordingMakeConnector<MC> {
            type Service = MC::Service;
            fn make_connector(
                &self,
                cluster: ClusterConfig<'_>,
            ) -> Result<Arc<dyn Connector<Service = Self::Service> + Send + Sync>, BoxError>
            {
                let connector = self.0.make_connector(cluster)?;
                Ok(Arc::new(RecordingConnector(connector, self.1.clone())))
            }
        }

        /// The endpoints the next config lists for the channel's one cluster.
        async fn listed(view: &mut CacheWatch<XdsConfigResult>) -> HashSet<EndpointAddress> {
            let config = view.next().await.unwrap().unwrap();
            let (_, cluster) = config.clusters().next().unwrap();
            let endpoints = cluster.unwrap().endpoints().unwrap();
            endpoints.map(|ep| ep.address().clone()).collect()
        }

        let cluster_name = "test-cluster";
        let (_, servers) = setup_grpc_servers(3).await;
        let cache = Arc::new(XdsCache::new());
        let publish = |servers: &[TestServer]| {
            publish_single_cluster_config(
                &cache,
                cluster_name,
                make_test_cluster(cluster_name),
                make_test_endpoints(cluster_name, servers),
            )
        };
        publish(&servers[..2]);

        // XdsLb connects only while polled; TowerP2c's discovery connects
        // eagerly either way.
        let (connects_tx, mut connects) = mpsc::unbounded_channel();
        let factory = LbBackend::XdsLb.cluster_factory::<_, TonicBody, TonicBody>(
            RecordingMakeConnector(
                super::grpc_make_connector(
                    crate::GrpcMakeConnector::new(),
                    super::ClusterCircuitBreakerRegistry::new_for_test(),
                ),
                connects_tx,
            ),
            #[cfg(feature = "_tls-any")]
            LbBackend::empty_cert_registry(),
            Arc::new(super::GrpcOutcomeClassifier),
        );
        let channel = build_xds_channel_from_factory(&cache, factory);
        let mut view = channel.xds_config();
        let initial = listed(&mut view).await;
        tokio::time::sleep(tokio::time::Duration::from_millis(50)).await;
        assert!(
            connects.is_empty(),
            "by_request={by_request}: connected idle"
        );

        let mut connected = HashSet::new();
        let mut expect_connected =
            async |connected: &mut HashSet<EndpointAddress>,
                   expected: &HashSet<EndpointAddress>| {
                let all = async {
                    while connected != expected {
                        connected.insert(connects.recv().await.unwrap());
                    }
                };
                let waited = tokio::time::timeout(tokio::time::Duration::from_secs(5), all).await;
                assert!(
                    waited.is_ok(),
                    "by_request={by_request}: connected {connected:?}"
                );
            };
        if by_request {
            let client = GreeterClient::new(channel.clone());
            let (successful, error_types, _) = send_grpc_requests(client, 1).await;
            assert_eq!(successful, 1, "{error_types:?}");
        } else {
            channel.connect();
        }
        expect_connected(&mut connected, &initial).await;

        publish(&servers);
        let all = listed(&mut view).await;
        assert_eq!(all.len(), 3);
        expect_connected(&mut connected, &all).await;

        // An EDS failure drops the cluster's balancer, so RPCs fail with the
        // note. Once EDS recovers, the new balancer connects every endpoint
        // again.
        cache.publish(Arc::new(XdsConfig {
            route_config: make_test_route_config(cluster_name),
            virtual_host_index: 0,
            clusters: HashMap::from([(
                cluster_name.to_string(),
                Ok(ClusterSnapshot {
                    cluster: make_test_cluster(cluster_name),
                    endpoints: None,
                    resolution_note: Some("EDS resource 'test-cluster': does not exist".into()),
                }),
            )]),
        }));
        let config = view.next().await.unwrap().unwrap();
        let (_, cluster) = config.clusters().next().unwrap();
        assert!(cluster.unwrap().endpoints().is_none());
        let mut client = GreeterClient::new(channel.clone());
        let failed = async {
            loop {
                if let Err(status) = client.say_hello(HelloRequest::default()).await {
                    break status;
                }
            }
        };
        let status = tokio::time::timeout(tokio::time::Duration::from_secs(5), failed)
            .await
            .expect("RPCs fail once the cluster has no endpoints");
        assert_eq!(status.code(), tonic::Code::Unavailable);
        assert!(status.message().contains("EDS resource 'test-cluster'"));
        publish(&servers);
        assert_eq!(listed(&mut view).await, all);
        expect_connected(&mut HashSet::new(), &all).await;

        shutdown(servers).await;
    }

    /// A cluster that leaves the route config and later rejoins it is served
    /// from its new resources, whether or not the router saw the route config
    /// without it.
    #[tokio::test]
    async fn test_xds_channel_serves_readded_cluster() {
        for backend in LB_BACKENDS {
            for coalesced in [false, true] {
                serves_readded_cluster(backend, coalesced).await;
            }
        }
    }

    async fn serves_readded_cluster(backend: LbBackend, coalesced: bool) {
        let settle = || async {
            tokio::time::sleep(tokio::time::Duration::from_millis(50)).await;
        };
        let cluster_name = "test-cluster";
        let (_, servers) = setup_grpc_servers(2).await;

        let cache = Arc::new(XdsCache::new());
        publish_single_cluster_config(
            &cache,
            cluster_name,
            make_test_cluster(cluster_name),
            make_test_endpoints(cluster_name, &servers[..1]),
        );
        let channel = build_xds_channel_from_cache(&cache, backend);

        let (successful, error_types, server_counts) =
            send_grpc_requests(GreeterClient::new(channel.clone()), 20).await;
        assert_eq!(successful, 20, "{backend:?}: {error_types:?}");
        assert_eq!(
            server_counts.keys().collect::<Vec<_>>(),
            ["server-0"],
            "{backend:?}"
        );

        // The cluster leaves the route config and then rejoins with complete
        // resources pointing at the second server.
        publish_single_cluster_config(
            &cache,
            "other-cluster",
            make_test_cluster("other-cluster"),
            make_test_endpoints("other-cluster", &[]),
        );
        if !coalesced {
            settle().await;
        }
        publish_single_cluster_config(
            &cache,
            cluster_name,
            make_test_cluster(cluster_name),
            make_test_endpoints(cluster_name, &servers[1..]),
        );
        settle().await;

        let (successful, error_types, server_counts) =
            send_grpc_requests(GreeterClient::new(channel), 20).await;
        assert_eq!(
            successful, 20,
            "{backend:?}, coalesced={coalesced}: {error_types:?}"
        );
        assert_eq!(
            server_counts.keys().collect::<Vec<_>>(),
            ["server-1"],
            "{backend:?}, coalesced={coalesced}"
        );

        shutdown(servers).await;
    }

    /// Builds cluster channels that hold each call until `released`, and reports
    /// each channel it builds with a receiver that closes when the channel is gone.
    struct HeldClusters {
        built: mpsc::UnboundedSender<(String, oneshot::Receiver<()>)>,
        called: mpsc::UnboundedSender<String>,
        released: watch::Receiver<bool>,
    }

    impl ClusterChannelFactory<http::Request<TonicBody>, http::Response<TonicBody>> for HeldClusters {
        fn make(
            &self,
            cluster_name: &str,
            _watches: ClusterWatches,
            connect: ConnectSignal,
        ) -> ClusterChannel<http::Request<TonicBody>, http::Response<TonicBody>> {
            let (dropped_tx, dropped_rx) = oneshot::channel::<()>();
            let _ = self.built.send((cluster_name.to_string(), dropped_rx));
            let name = cluster_name.to_string();
            let called = self.called.clone();
            let released = self.released.clone();
            let svc = tower::service_fn(
                move |_| -> BoxFuture<Result<http::Response<TonicBody>, BoxError>> {
                    // Owned by the service, so it closes once the channel is gone.
                    let _ = &dropped_tx;
                    let _ = called.send(name.clone());
                    let mut released = released.clone();
                    Box::pin(async move {
                        let _ = released.wait_for(|released| *released).await;
                        Err("released".into())
                    })
                },
            );
            ClusterChannel::from_service(svc, connect)
        }
    }

    /// A cluster's client outlives the route config that references it only
    /// for as long as RPCs routed to it are in flight.
    #[tokio::test]
    async fn test_xds_channel_drops_client_of_removed_cluster() {
        use tokio::sync::oneshot::error::TryRecvError;

        let (built_tx, mut built) = mpsc::unbounded_channel();
        let (called_tx, mut called) = mpsc::unbounded_channel();
        let (release, released) = watch::channel(false);
        let cache = Arc::new(XdsCache::new());
        cache.publish_route_config_for_test(make_test_route_config("cluster-a"));
        let factory = HeldClusters {
            built: built_tx,
            called: called_tx,
            released,
        };
        let channel = build_xds_channel_from_factory(&cache, Arc::new(factory));
        let (name, mut a_dropped) = built.recv().await.unwrap();
        assert_eq!(name, "cluster-a");

        let mut client = GreeterClient::new(channel.clone());
        let mut rpc = std::pin::pin!(client.say_hello(HelloRequest::default()));
        tokio::select! {
            _ = &mut rpc => panic!("the RPC completed before it was released"),
            name = called.recv() => assert_eq!(name.unwrap(), "cluster-a"),
        }

        // The cluster leaves the route config while the RPC is in flight, which
        // keeps the client alive.
        cache.publish_route_config_for_test(make_test_route_config("cluster-b"));
        let (name, mut b_dropped) = built.recv().await.unwrap();
        assert_eq!(name, "cluster-b");
        tokio::time::sleep(tokio::time::Duration::from_millis(50)).await;
        assert_eq!(a_dropped.try_recv(), Err(TryRecvError::Empty));

        // Once the RPC completes, the client is dropped, though the channel and
        // the other cluster's client remain.
        release.send_replace(true);
        assert!(rpc.await.is_err());
        let dropped =
            tokio::time::timeout(tokio::time::Duration::from_secs(1), &mut a_dropped).await;
        assert!(dropped.is_ok(), "cluster-a's client outlived its RPC");
        assert_eq!(b_dropped.try_recv(), Err(TryRecvError::Empty));
        drop(channel);
    }

    /// The CDS `max_requests` limit is enforced on the request path.
    #[tokio::test]
    async fn test_xds_channel_enforces_cds_circuit_breaking_limit() {
        for backend in LB_BACKENDS {
            enforces_cds_circuit_breaking_limit(backend).await;
        }
    }

    async fn enforces_cds_circuit_breaking_limit(backend: LbBackend) {
        let cluster_name = "test-cluster";
        let (_, servers) = setup_grpc_servers(1).await;
        let cache = Arc::new(XdsCache::new());
        publish_single_cluster_config(
            &cache,
            cluster_name,
            make_test_cluster_with_circuit_breaking(
                cluster_name,
                CircuitBreakingConfig {
                    max_requests: Some(0),
                },
            ),
            make_test_endpoints(cluster_name, &servers),
        );

        let error = GreeterClient::new(build_xds_channel_from_cache(&cache, backend))
            .say_hello(HelloRequest {
                name: "limited".to_string(),
            })
            .await
            .unwrap_err();
        assert_circuit_breaker_drop(&error, 0);

        shutdown(servers).await;
    }

    /// Before the initial CDS-completed snapshot publishes, requests wait
    /// rather than slipping past or failing early, then see the cluster limit.
    #[tokio::test]
    async fn test_xds_channel_waits_for_cds_before_circuit_breaking() {
        for backend in LB_BACKENDS {
            waits_for_cds_before_circuit_breaking(backend).await;
        }
    }

    async fn waits_for_cds_before_circuit_breaking(backend: LbBackend) {
        let cluster_name = "test-cluster";
        let (_, servers) = setup_grpc_servers(1).await;

        let cache = Arc::new(XdsCache::new());
        let mut client = GreeterClient::new(build_xds_channel_from_cache(&cache, backend));
        let mut request = Box::pin(client.say_hello(HelloRequest {
            name: "wait-for-cds".to_string(),
        }));
        let early =
            tokio::time::timeout(tokio::time::Duration::from_millis(20), request.as_mut()).await;
        assert!(early.is_err(), "{backend:?}: request should wait for CDS");

        publish_single_cluster_config(
            &cache,
            cluster_name,
            make_test_cluster_with_circuit_breaking(
                cluster_name,
                CircuitBreakingConfig {
                    max_requests: Some(0),
                },
            ),
            make_test_endpoints(cluster_name, &servers),
        );
        let error = tokio::time::timeout(tokio::time::Duration::from_secs(2), request)
            .await
            .expect("request should complete after CDS update")
            .unwrap_err();
        assert_circuit_breaker_drop(&error, 0);

        shutdown(servers).await;
    }

    /// Top-level `XdsConfigError` and per-cluster `ClusterError` both surface
    /// `tonic::Code::Unavailable` to gRPC callers, and a subsequent valid
    /// snapshot recovers cleanly.
    #[tokio::test]
    async fn test_xds_channel_surfaces_unavailable_on_config_and_cluster_errors() {
        for backend in LB_BACKENDS {
            surfaces_unavailable_on_config_and_cluster_errors(backend).await;
        }
    }

    async fn surfaces_unavailable_on_config_and_cluster_errors(backend: LbBackend) {
        let cluster_name = "test-cluster";
        let (_, servers) = setup_grpc_servers(1).await;
        let cache = Arc::new(XdsCache::new());
        let channel = build_xds_channel_from_cache(&cache, backend);
        let mut client = GreeterClient::new(channel);

        // 1. Per-cluster CDS/EDS failure surfaces UNAVAILABLE.
        cache.publish(Arc::new(XdsConfig {
            route_config: make_test_route_config(cluster_name),
            virtual_host_index: 0,
            clusters: HashMap::from([(
                cluster_name.to_string(),
                Err(ClusterError(
                    "CDS resource 'test-cluster': does not exist".into(),
                )),
            )]),
        }));
        tokio::time::sleep(tokio::time::Duration::from_millis(20)).await;

        let status = client
            .say_hello(HelloRequest {
                name: "cluster-err".into(),
            })
            .await
            .unwrap_err();
        assert_eq!(status.code(), tonic::Code::Unavailable, "{backend:?}");
        assert!(
            status.message().contains("CDS resource 'test-cluster'"),
            "{backend:?}: {}",
            status.message()
        );

        // 2. Top-level LDS/RDS failure surfaces UNAVAILABLE.
        cache.publish_error(XdsConfigError(
            "LDS resource 'test-service': does not exist".into(),
        ));
        tokio::time::sleep(tokio::time::Duration::from_millis(20)).await;

        let status = client
            .say_hello(HelloRequest {
                name: "config-err".into(),
            })
            .await
            .unwrap_err();
        assert_eq!(status.code(), tonic::Code::Unavailable, "{backend:?}");
        assert!(
            status.message().contains("LDS resource 'test-service'"),
            "{backend:?}: {}",
            status.message()
        );

        // 3. Subsequent valid snapshot recovers RPCs cleanly.
        publish_single_cluster_config(
            &cache,
            cluster_name,
            make_test_cluster(cluster_name),
            make_test_endpoints(cluster_name, &servers),
        );
        tokio::time::sleep(tokio::time::Duration::from_millis(50)).await;

        let resp = client
            .say_hello(HelloRequest {
                name: "recovered".into(),
            })
            .await
            .expect("RPC succeeds after valid snapshot");
        assert!(resp.into_inner().message.contains("recovered"));

        shutdown(servers).await;
    }

    #[test]
    fn config_stores_call_credentials() {
        #[derive(Debug)]
        struct DummyCreds;
        #[tonic::async_trait]
        impl crate::TonicCallCredentials for DummyCreds {
            async fn get_request_metadata(
                &self,
                _metadata: &mut tonic::metadata::MetadataMap,
            ) -> Result<(), tonic::Status> {
                Ok(())
            }
        }
        let config = XdsChannelConfig::new(XdsUri::parse("xds:///svc").unwrap())
            .with_call_credentials(std::sync::Arc::new(DummyCreds));
        assert!(config.xds_client.is_some());
    }

    /// A pool whose clients point at a port nothing listens on.
    fn test_pool() -> XdsClientPool {
        XdsClientPool::builder()
            .with_bootstrap(test_bootstrap())
            .build()
            .unwrap()
    }

    fn test_bootstrap() -> BootstrapConfig {
        BootstrapConfig::from_json(
            r#"{"xds_servers":[{"server_uri":"http://127.0.0.1:1","channel_creds":[{"type":"insecure"}]}],"node":{"id":"test"}}"#,
        )
        .unwrap()
    }

    #[tokio::test]
    async fn xds_client_pool_rejects_channel_client_settings() {
        use super::BuildError;

        struct NoopRecorder;
        impl xds_client::MetricsRecorder for NoopRecorder {
            fn add_counter_u64(
                &self,
                _: &'static xds_client::Instrument,
                _: u64,
                _: &[xds_client::KeyValue],
            ) {
            }
            fn add_up_down_counter_i64(
                &self,
                _: &'static xds_client::Instrument,
                _: i64,
                _: &[xds_client::KeyValue],
            ) {
            }
            fn record_histogram_f64(
                &self,
                _: &'static xds_client::Instrument,
                _: f64,
                _: &[xds_client::KeyValue],
            ) {
            }
            fn record_gauge_i64(
                &self,
                _: &'static xds_client::Instrument,
                _: i64,
                _: &[xds_client::KeyValue],
            ) {
            }
        }

        let pool = test_pool();
        let builders = [
            XdsChannelBuilder::new(test_config().with_bootstrap(test_bootstrap())),
            XdsChannelBuilder::new(test_config().with_max_decoding_message_size(1)),
            XdsChannelBuilder::new(
                test_config().with_ads_keep_alive(None, std::time::Duration::from_secs(1)),
            ),
            XdsChannelBuilder::new(test_config().with_resource_initial_timeout(None)),
            XdsChannelBuilder::new(
                test_config().with_ads_retry_policy(xds_client::RetryPolicy::default()),
            ),
            XdsChannelBuilder::new(test_config()).with_control_plane_connector(
                crate::client::pool::GrpcControlPlaneConnector::new(&test_bootstrap()).unwrap(),
            ),
            XdsChannelBuilder::new(test_config()).with_metrics_recorder(Arc::new(NoopRecorder)),
        ];
        for builder in builders {
            let error = builder
                .with_xds_client_pool(pool.clone())
                .build_grpc_channel()
                .unwrap_err();
            assert!(
                matches!(error, BuildError::ConflictsWithXdsClientPool),
                "{error}"
            );
        }

        // Per-channel data-plane settings do not conflict with a shared XdsClientPool.
        XdsChannelBuilder::new(
            test_config()
                .with_default_max_requests(None)
                .with_route_ready_timeout(None),
        )
        .with_xds_client_pool(pool)
        .build_grpc_channel()
        .unwrap();
    }

    #[tokio::test]
    async fn xds_client_pool_key_defaults_to_target() {
        let pool = test_pool();
        let config = test_config();
        let target = config.target_uri.to_string();
        let _channel = XdsChannelBuilder::new(config)
            .with_xds_client_pool(pool.clone())
            .build_grpc_channel()
            .unwrap();

        let client = pool.get_or_create(&target).unwrap();
        assert_eq!(Arc::strong_count(&client), 2, "channel holds the client");
    }

    #[cfg(feature = "_tls-any")]
    #[test]
    fn a65_missing_certificate_file_fails_channel_build() {
        use super::BuildError;
        use crate::BootstrapConfig;
        use crate::xds::cert_provider::CertProviderError;

        let bootstrap = BootstrapConfig::from_json(
            r#"{
                "xds_servers": [{
                    "server_uri": "xds.example.com:443",
                    "channel_creds": [{
                        "type": "tls",
                        "config": {
                            "ca_certificate_file": "/definitely/missing/a65-ca.pem"
                        }
                    }]
                }]
            }"#,
        )
        .unwrap();
        let config = test_config().with_bootstrap(bootstrap);

        let error = XdsChannelBuilder::new(config)
            .build_grpc_channel()
            .unwrap_err();
        assert!(matches!(
            &error,
            BuildError::AdsTls(CertProviderError::FileRead { .. })
        ));
        assert!(std::error::Error::source(&error).is_some());
    }

    /// Smoke test: verifies builder wiring with a disconnected XdsClient
    /// doesn't panic during construction.
    #[tokio::test]
    async fn test_build_grpc_channel_from_runtime_smoke() {
        use super::XdsRuntimeParts;
        use crate::xds::resource_manager::XdsResourceManager;

        let cache = Arc::new(XdsCache::new());
        let xds_client = xds_client::XdsClient::disconnected();
        let resource_manager = XdsResourceManager::new(
            xds_client.clone(),
            cache.clone(),
            "test-listener".into(),
            "test-listener",
        );
        let xds_client = Arc::new(xds_client);

        let builder = XdsChannelBuilder::new(test_config());

        #[cfg(feature = "_tls-any")]
        let parts = {
            use crate::xds::cert_provider::CertProviderRegistry;
            let cert_provider_registry = Arc::new(
                CertProviderRegistry::from_bootstrap(&Default::default(), Default::default())
                    .unwrap(),
            );
            XdsRuntimeParts {
                cache,
                xds_client,
                resource_manager,
                cert_provider_registry,
            }
        };
        #[cfg(not(feature = "_tls-any"))]
        let parts = XdsRuntimeParts {
            cache,
            xds_client,
            resource_manager,
        };
        let _channel = builder.build_grpc_channel_from_runtime(parts);
        // Construction should succeed without panicking.
    }

    fn test_runtime_parts(cache: &Arc<XdsCache>) -> super::XdsRuntimeParts {
        use crate::xds::resource_manager::XdsResourceManager;

        let xds_client = xds_client::XdsClient::disconnected();
        let resource_manager = XdsResourceManager::new(
            xds_client.clone(),
            cache.clone(),
            "test-listener".into(),
            "test-listener",
        );
        let xds_client = Arc::new(xds_client);

        #[cfg(feature = "_tls-any")]
        {
            use crate::xds::cert_provider::CertProviderRegistry;
            let cert_provider_registry = Arc::new(
                CertProviderRegistry::from_bootstrap(&Default::default(), Default::default())
                    .unwrap(),
            );
            super::XdsRuntimeParts {
                cache: cache.clone(),
                xds_client,
                resource_manager,
                cert_provider_registry,
            }
        }
        #[cfg(not(feature = "_tls-any"))]
        {
            super::XdsRuntimeParts {
                cache: cache.clone(),
                xds_client,
                resource_manager,
            }
        }
    }

    #[tokio::test]
    async fn channel_respects_default_max_requests_knob() {
        let cluster_name = "test-cluster";
        let (_, servers) = setup_grpc_servers(1).await;

        let cache = Arc::new(XdsCache::new());
        // CDS omits circuit_breakers (`max_requests: None`).
        publish_single_cluster_config(
            &cache,
            cluster_name,
            make_test_cluster_with_circuit_breaking(cluster_name, CircuitBreakingConfig::default()),
            make_test_endpoints(cluster_name, &servers),
        );

        // 1. Custom fallback limit `Some(0)` drops requests when CDS omits circuit_breakers.
        let zero_channel = XdsChannelBuilder::new(test_config().with_default_max_requests(Some(0)))
            .build_grpc_channel_from_runtime(test_runtime_parts(&cache));
        let error = GreeterClient::new(zero_channel)
            .say_hello(HelloRequest {
                name: "zero-fallback".to_string(),
            })
            .await
            .unwrap_err();
        assert_circuit_breaker_drop(&error, 0);

        // 2. Disabling fallback (`None`) lets unconfigured clusters pass through,
        //    while still enforcing explicit CDS `max_requests`.
        let unlimited_channel =
            XdsChannelBuilder::new(test_config().with_default_max_requests(None))
                .build_grpc_channel_from_runtime(test_runtime_parts(&cache));
        let mut client = GreeterClient::new(unlimited_channel);
        client
            .say_hello(HelloRequest {
                name: "unconfigured-ok".to_string(),
            })
            .await
            .expect("unconfigured cluster should not be limited when default_max_requests is None");

        publish_single_cluster_config(
            &cache,
            cluster_name,
            make_test_cluster_with_circuit_breaking(
                cluster_name,
                CircuitBreakingConfig {
                    max_requests: Some(0),
                },
            ),
            make_test_endpoints(cluster_name, &servers),
        );
        // Give the router watch task time to forward the CDS update.
        tokio::time::sleep(tokio::time::Duration::from_millis(50)).await;
        let error = client
            .say_hello(HelloRequest {
                name: "explicit-cds-zero".to_string(),
            })
            .await
            .unwrap_err();
        assert_circuit_breaker_drop(&error, 0);

        shutdown(servers).await;
    }

    /// The builder's pre-LB interceptor runs on every attempt, and the retry
    /// layer treats an override's result like the cluster's: the interceptor
    /// overrides the first attempt to a server that fails it with UNAVAILABLE,
    /// and the retry continues to the cluster.
    #[tokio::test]
    async fn pre_lb_interceptor_runs_on_each_attempt() {
        use crate::testutil::grpc::{spawn_fail_first_n_server, spawn_greeter_server};
        use crate::{PreLbAction, RoutedCluster};
        use tower::ServiceExt;

        let cluster_name = "test-cluster";
        let prod = spawn_greeter_server("prod", None, None).await.unwrap();
        let dev = spawn_fail_first_n_server("dev", 1).await.unwrap();

        let cache = Arc::new(XdsCache::new());
        cache.publish(Arc::new(XdsConfig {
            route_config: make_retrying_route_config(cluster_name),
            virtual_host_index: 0,
            clusters: HashMap::from([(
                cluster_name.to_string(),
                Ok(ClusterSnapshot {
                    cluster: make_test_cluster(cluster_name),
                    endpoints: Some(make_test_endpoints(
                        cluster_name,
                        std::slice::from_ref(&prod),
                    )),
                    resolution_note: None,
                }),
            )]),
        }));

        // Each attempt's cluster and `grpc-previous-rpc-attempts`.
        let attempts = Arc::new(Mutex::new(Vec::<(String, Option<String>)>::new()));
        let interceptor = {
            let attempts = Arc::clone(&attempts);
            let dev = dev.channel.clone();
            move |request: http::Request<TonicBody>, cluster: &RoutedCluster| {
                let previous = request
                    .headers()
                    .get("grpc-previous-rpc-attempts")
                    .map(|value| value.to_str().unwrap().to_owned());
                let retry = previous.is_some();
                let name = cluster.config().name().to_owned();
                attempts.lock().unwrap().push((name, previous));
                if retry {
                    return PreLbAction::Continue(request);
                }
                let response = dev.clone().oneshot(request);
                PreLbAction::Override(Box::pin(async move { Ok(response.await?) }))
            }
        };
        let channel = XdsChannelBuilder::new(test_config())
            .with_pre_lb_interceptor(Arc::new(interceptor))
            .build_grpc_channel_from_runtime(test_runtime_parts(&cache));

        let reply = GreeterClient::new(channel)
            .say_hello(HelloRequest {
                name: "qd".to_string(),
            })
            .await
            .expect("the retry should succeed on the cluster");
        assert_eq!(reply.into_inner().message, "prod: qd");

        assert_eq!(
            *attempts.lock().unwrap(),
            [
                (cluster_name.to_owned(), None),
                (cluster_name.to_owned(), Some("1".to_owned())),
            ],
            "an attempt and one retry"
        );

        shutdown(vec![prod, dev]).await;
    }

    /// A call's attempts keep the CDS resource the call was routed with: once
    /// a CDS update reaches the router, new calls see it, but the retry of an
    /// earlier call does not.
    #[tokio::test]
    async fn pre_lb_interceptor_retry_keeps_the_routed_cds() {
        use crate::testutil::grpc::spawn_greeter_server;
        use crate::{PreLbAction, RoutedCluster};
        use tokio::sync::{Notify, oneshot};

        let cluster_name = "test-cluster";
        let prod = spawn_greeter_server("prod", None, None).await.unwrap();
        let route_config = make_retrying_route_config(cluster_name);
        let endpoints = make_test_endpoints(cluster_name, std::slice::from_ref(&prod));
        let cache = Arc::new(XdsCache::new());
        // Publishes a CDS update, told apart by its request limit.
        let publish = |max_requests| {
            cache.publish(Arc::new(XdsConfig {
                route_config: Arc::clone(&route_config),
                virtual_host_index: 0,
                clusters: HashMap::from([(
                    cluster_name.to_string(),
                    Ok(ClusterSnapshot {
                        cluster: make_test_cluster_with_circuit_breaking(
                            cluster_name,
                            CircuitBreakingConfig { max_requests },
                        ),
                        endpoints: Some(Arc::clone(&endpoints)),
                        resolution_note: None,
                    }),
                )]),
            }));
        };
        publish(None);

        // Each attempt's request limit. The first attempt waits for `release`,
        // then fails with UNAVAILABLE so that its call retries.
        let limits = Arc::new(Mutex::new(Vec::new()));
        let first_attempt = Arc::new(Notify::new());
        let (release, released) = oneshot::channel::<()>();
        let interceptor = {
            let limits = Arc::clone(&limits);
            let first_attempt = Arc::clone(&first_attempt);
            let released = Mutex::new(Some(released));
            move |request: http::Request<TonicBody>, cluster: &RoutedCluster| {
                let max_requests = cluster.config().circuit_breaking.max_requests;
                limits.lock().unwrap().push(max_requests);
                let Some(released) = released.lock().unwrap().take() else {
                    return PreLbAction::Continue(request);
                };
                first_attempt.notify_one();
                PreLbAction::Override(Box::pin(async move {
                    let _ = released.await;
                    Ok(tonic::Status::unavailable("retry").into_http())
                }))
            }
        };
        let channel = XdsChannelBuilder::new(test_config())
            .with_pre_lb_interceptor(Arc::new(interceptor))
            .build_grpc_channel_from_runtime(test_runtime_parts(&cache));
        let mut client = GreeterClient::new(channel);

        let routed = tokio::spawn({
            let mut client = client.clone();
            async move {
                client
                    .say_hello(HelloRequest {
                        name: "routed".to_string(),
                    })
                    .await
            }
        });
        tokio::time::timeout(
            tokio::time::Duration::from_secs(5),
            first_attempt.notified(),
        )
        .await
        .expect("the first attempt should reach the interceptor");

        // Let the router publish a CDS update, which a new call sees.
        publish(Some(100));
        tokio::task::yield_now().await;
        client
            .say_hello(HelloRequest {
                name: "updated".to_string(),
            })
            .await
            .expect("the new call should succeed");

        release.send(()).unwrap();
        let reply = routed
            .await
            .unwrap()
            .expect("the retry should succeed on the cluster");
        assert_eq!(reply.into_inner().message, "prod: routed");
        assert_eq!(
            *limits.lock().unwrap(),
            [None, Some(100), None],
            "the new call sees the update, and the retry the routed CDS"
        );

        shutdown(vec![prod]).await;
    }

    #[tokio::test(start_paused = true)]
    async fn channel_respects_route_ready_timeout_knob() {
        // 1. Custom short route_ready_timeout fires after 2s instead of 30s.
        let short_cache = Arc::new(XdsCache::new());
        let short_channel = XdsChannelBuilder::new(
            test_config().with_route_ready_timeout(Some(std::time::Duration::from_secs(2))),
        )
        .build_grpc_channel_from_runtime(test_runtime_parts(&short_cache));
        let mut short_client = GreeterClient::new(short_channel);
        let mut call = Box::pin(short_client.say_hello(HelloRequest {
            name: "short-wait".to_string(),
        }));
        assert!(futures_util::poll!(call.as_mut()).is_pending());
        tokio::time::advance(std::time::Duration::from_millis(1_900)).await;
        assert!(futures_util::poll!(call.as_mut()).is_pending());
        tokio::time::advance(std::time::Duration::from_millis(200)).await;
        let status = call.await.unwrap_err();
        let routing_err = std::error::Error::source(&status)
            .and_then(|err| err.downcast_ref::<crate::xds::routing::RoutingError>());
        assert!(
            matches!(
                routing_err,
                Some(crate::xds::routing::RoutingError::NotReady)
            ),
            "expected RoutingError::NotReady, got status={status:?}, source={routing_err:?}"
        );

        // 2. Disabling route_ready_timeout (`None`) waits past the 30s default,
        //    while per-RPC deadlines (`grpc-timeout`) still cancel the call.
        let disabled_cache = Arc::new(XdsCache::new());
        let disabled_channel = XdsChannelBuilder::new(test_config().with_route_ready_timeout(None))
            .build_grpc_channel_from_runtime(test_runtime_parts(&disabled_cache));
        let mut no_deadline_client = GreeterClient::new(disabled_channel.clone());
        let mut no_deadline_call = Box::pin(no_deadline_client.say_hello(HelloRequest {
            name: "wait-indefinitely".to_string(),
        }));
        assert!(futures_util::poll!(no_deadline_call.as_mut()).is_pending());
        tokio::time::advance(std::time::Duration::from_secs(60)).await;
        assert!(
            futures_util::poll!(no_deadline_call.as_mut()).is_pending(),
            "call without deadline should stay pending past 30s when route_ready_timeout is None"
        );

        let mut deadline_client = GreeterClient::new(disabled_channel);
        let mut req = tonic::Request::new(HelloRequest {
            name: "per-rpc-deadline".to_string(),
        });
        req.set_timeout(std::time::Duration::from_secs(5));
        let mut deadline_call = Box::pin(deadline_client.say_hello(req));
        assert!(futures_util::poll!(deadline_call.as_mut()).is_pending());
        tokio::time::advance(std::time::Duration::from_secs(6)).await;
        let status = deadline_call.await.unwrap_err();
        assert_eq!(status.code(), tonic::Code::DeadlineExceeded);
    }

    /// Minimal body whose `Clone` `Data`/`Error` satisfy `SharedBody`'s bounds.
    struct TestBody(Option<bytes::Bytes>);

    impl http_body::Body for TestBody {
        type Data = bytes::Bytes;
        type Error = std::convert::Infallible;
        fn poll_frame(
            mut self: std::pin::Pin<&mut Self>,
            _cx: &mut Context<'_>,
        ) -> Poll<Option<Result<http_body::Frame<Self::Data>, Self::Error>>> {
            Poll::Ready(self.0.take().map(|b| Ok(http_body::Frame::data(b))))
        }
    }

    /// Endpoint that replies with a fixed `x-echo` marker header.
    #[derive(Clone)]
    struct EchoEndpoint;

    impl tower::Service<super::Request<shared_http_body::SharedBody<TestBody>>> for EchoEndpoint {
        type Response = super::Response<TestBody>;
        type Error = tower::BoxError;
        type Future = crate::common::async_util::BoxFuture<Result<Self::Response, Self::Error>>;
        fn poll_ready(&mut self, _cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
            Poll::Ready(Ok(()))
        }
        fn call(
            &mut self,
            _req: super::Request<shared_http_body::SharedBody<TestBody>>,
        ) -> Self::Future {
            Box::pin(async move {
                let mut resp = super::Response::new(TestBody(None));
                resp.headers_mut()
                    .insert("x-echo", http::HeaderValue::from_static("ok"));
                Ok(resp)
            })
        }
    }

    struct MockHttpDiscovery;

    impl ClusterDiscovery<EndpointAddress, EndpointChannel<EchoEndpoint>> for MockHttpDiscovery {
        fn discover_cluster(
            &self,
            _cluster_name: &str,
            _watches: ClusterWatches,
        ) -> BoxDiscover<EndpointAddress, EndpointChannel<EchoEndpoint>> {
            let (tx, rx) = mpsc::channel(16);
            tokio::spawn(async move {
                let addr = EndpointAddress::new("127.0.0.1", 1);
                let change = Change::Insert(addr, EndpointChannel::new(EchoEndpoint));
                let _ = tx.send(Ok(change)).await;
            });
            Box::pin(tokio_stream::wrappers::ReceiverStream::new(rx))
        }
    }

    struct StaticRouter;

    impl Router for StaticRouter {
        fn acquire(&self) -> crate::client::route::AcquiredConfig {
            crate::client::route::AcquiredConfig::Ready(Arc::new(Default::default()))
        }
        fn route(
            &self,
            _input: &RouteInput<'_>,
            _config: &crate::client::route::RoutingSnapshot,
        ) -> Result<RouteDecision, crate::xds::routing::RoutingError> {
            Ok(RouteDecision {
                cluster: "test-cluster".to_string(),
                request_hash: None,
                retry_config: None,
                max_stream_duration: None,
                cluster_ref: None,
                cluster_cds: None,
            })
        }
    }

    /// The transport-generic stack routes an arbitrary (non-gRPC) body through
    /// routing -> retry -> load balancing to a custom endpoint service.
    #[tokio::test]
    async fn test_transport_generic_channel_routes_non_grpc_body() {
        use crate::client::retry::RetryLayer;
        use crate::client::route::XdsRoutingLayer;
        use tower::{Service, ServiceExt};

        let builder = XdsChannelBuilder::new(test_config());
        let discovery: Arc<dyn ClusterDiscovery<EndpointAddress, EndpointChannel<EchoEndpoint>>> =
            Arc::new(MockHttpDiscovery);
        let factory = TowerP2cClusterChannelFactory::new(discovery);
        let connect = ConnectSignal::default();
        let router = LazyClusters::wrap(Arc::new(StaticRouter), {
            let connect = connect.clone();
            move |name| {
                ClusterRef::from_channel::<
                    super::Request<shared_http_body::SharedBody<TestBody>>,
                    super::Response<TestBody>,
                >(
                    name,
                    factory.make(name, ClusterWatches::closed(), connect.clone()),
                )
            }
        });
        let routing_layer = XdsRoutingLayer::new(
            router,
            None,
            builder.authority(),
            DeadlinePolicy::headers_only(),
        );
        let retry_layer = RetryLayer::new(Arc::new(RetrySharedConfig::grpc_default()));

        let mut channel = builder.assemble_channel_stack::<
            TestBody,
            shared_http_body::SharedBody<TestBody>,
            TestBody,
            _,
        >(
            routing_layer,
            retry_layer,
            |req| req,
            None,
            connect,
            Arc::new(XdsCache::new()),
            None,
        );

        let request = super::Request::new(TestBody(Some(bytes::Bytes::from_static(b"hi"))));
        let response = channel
            .ready()
            .await
            .unwrap()
            .call(request)
            .await
            .expect("transport-generic request should route and respond");
        assert_eq!(response.headers().get("x-echo").unwrap(), "ok");
    }

    /// Custom connector whose endpoint consumes the retry-buffered `SharedBody`
    /// directly — the shape a hyper/HTTP transport uses.
    struct MockHttpConnector;

    impl crate::client::endpoint::Connector for MockHttpConnector {
        type Service = EndpointChannel<EchoEndpoint>;
        fn connect(
            &self,
            _endpoint: &crate::client::endpoint::XdsEndpoint,
        ) -> crate::common::async_util::BoxFuture<Self::Service> {
            Box::pin(async move { EndpointChannel::new(EchoEndpoint) })
        }
    }

    struct MockHttpMakeConnector;

    impl crate::client::endpoint::MakeConnector for MockHttpMakeConnector {
        type Service = EndpointChannel<EchoEndpoint>;
        fn make_connector(
            &self,
            _cluster: crate::client::endpoint::ClusterConfig<'_>,
        ) -> Result<
            Arc<dyn crate::client::endpoint::Connector<Service = Self::Service> + Send + Sync>,
            tower::BoxError,
        > {
            Ok(Arc::new(MockHttpConnector))
        }
    }

    /// Compile-time proof that the public transport-generic entry point is
    /// satisfiable by a custom `MakeConnector` (the HTTP-transport shape).
    const _: fn() = || {
        let _ =
            XdsChannelBuilder::build_transport_channel::<MockHttpMakeConnector, TestBody, TestBody>;
    };

    #[test]
    fn transport_channel_rejects_a_pre_lb_interceptor() {
        let builder = XdsChannelBuilder::new(test_config()).with_pre_lb_interceptor(Arc::new(
            |request: http::Request<TonicBody>, _: &crate::RoutedCluster| {
                crate::PreLbAction::Continue(request)
            },
        ));
        let result =
            builder.build_transport_channel::<_, TestBody, TestBody>(MockHttpMakeConnector);
        assert!(matches!(
            result,
            Err(super::BuildError::PreLbInterceptorRequiresGrpc)
        ));
    }

    type GrpcConnector = Arc<
        dyn crate::client::endpoint::Connector<Service = EndpointChannel<Channel>> + Send + Sync,
    >;

    /// Wraps the built-in gRPC connector to dial `Endpoint.hostname` on the
    /// primary address's port.
    struct HostnameConnector(GrpcConnector);

    impl crate::client::endpoint::Connector for HostnameConnector {
        type Service = EndpointChannel<Channel>;
        fn connect(
            &self,
            endpoint: &crate::client::endpoint::XdsEndpoint,
        ) -> crate::common::async_util::BoxFuture<Self::Service> {
            let host = endpoint
                .hostname()
                .expect("test endpoints carry a hostname");
            let target = EndpointAddress::new(host, endpoint.address().port());
            self.0.connect(&target.into())
        }
    }

    struct HostnameMakeConnector;

    impl crate::client::endpoint::MakeConnector for HostnameMakeConnector {
        type Service = EndpointChannel<Channel>;
        fn make_connector(
            &self,
            cluster: crate::client::endpoint::ClusterConfig<'_>,
        ) -> Result<GrpcConnector, tower::BoxError> {
            let inner = crate::GrpcMakeConnector::new().make_connector(cluster)?;
            Ok(Arc::new(HostnameConnector(inner)))
        }
    }

    /// A custom connector is handed `Endpoint.hostname` and can dial it in
    /// place of the primary address, which here is unroutable.
    #[tokio::test]
    async fn custom_connector_dials_endpoint_hostname() {
        for backend in LB_BACKENDS {
            dials_endpoint_hostname(backend).await;
        }
    }

    async fn dials_endpoint_hostname(backend: LbBackend) {
        use crate::client::endpoint::XdsEndpoint;
        use crate::xds::resource::endpoints::{HealthStatus, LocalityEndpoints, ResolvedEndpoint};
        use tonic::body::Body as TonicBody;

        let cluster_name = "test-cluster";
        let (_, servers) = setup_grpc_servers(1).await;
        let port = servers[0].addr.port();

        let cache = Arc::new(XdsCache::new());
        publish_single_cluster_config(
            &cache,
            cluster_name,
            make_test_cluster(cluster_name),
            Arc::new(EndpointsResource {
                cluster_name: cluster_name.to_string(),
                localities: vec![LocalityEndpoints {
                    locality: None,
                    endpoints: vec![ResolvedEndpoint {
                        // TEST-NET-1 (RFC 5737): dialing it would time out.
                        endpoint: Arc::new(
                            XdsEndpoint::new(EndpointAddress::new("192.0.2.1", port))
                                .with_hostname("localhost"),
                        ),
                        health_status: HealthStatus::Healthy,
                        load_balancing_weight: 1,
                    }],
                    load_balancing_weight: 100,
                    priority: 0,
                }],
            }),
        );

        let factory = backend.cluster_factory::<HostnameMakeConnector, TonicBody, TonicBody>(
            HostnameMakeConnector,
            #[cfg(feature = "_tls-any")]
            LbBackend::empty_cert_registry(),
            Arc::new(super::GrpcOutcomeClassifier),
        );
        let channel = build_xds_channel_from_factory(&cache, factory);

        let num_requests = 10;
        let (successful, error_types, _) =
            send_grpc_requests(GreeterClient::new(channel), num_requests).await;
        assert_eq!(
            successful, num_requests,
            "{backend:?}: expected every request to reach the server via its hostname. \
             Errors: {error_types:?}",
        );

        for server in servers {
            let _ = server.shutdown.send(());
            let _ = server.handle.await;
        }
    }
}
