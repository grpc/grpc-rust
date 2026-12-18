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

use std::fmt::Debug;
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::oneshot;

use crate::async_trait;
use crate::client::Invoke;
use crate::client::boxed::BoxInvoker;
use crate::core::Address;
use crate::core::ArcAddress;
use crate::core::ConnectionInfo;
use crate::credentials::ChannelCredentials;
use crate::credentials::client::ClientHandshakeInfo;
use crate::credentials::common::Authority;
use crate::rt::GrpcRuntime;

pub(crate) mod http_connect;
mod registry;

pub(crate) mod tonic;

pub(crate) use registry::GLOBAL_TRANSPORT_REGISTRY;
pub(crate) use registry::TransportRegistry;

// TODO: The following options are specific to HTTP/2. We should
// instead pass an `Attribute` like struct to the connect method instead which
// can hold config relevant to a particular transport.
#[derive(Clone)]
pub(crate) struct TransportOptions {
    pub(crate) init_stream_window_size: Option<u32>,
    pub(crate) init_connection_window_size: Option<u32>,
    pub(crate) http2_keep_alive_interval: Option<Duration>,
    pub(crate) http2_keep_alive_timeout: Option<Duration>,
    pub(crate) http2_keep_alive_while_idle: Option<bool>,
    pub(crate) http2_max_header_list_size: Option<u32>,
    pub(crate) http2_adaptive_window: bool,
    pub(crate) tcp_keepalive: Option<Duration>,
    pub(crate) tcp_nodelay: bool,
}

impl Default for TransportOptions {
    fn default() -> Self {
        TransportOptions {
            init_stream_window_size: None,
            init_connection_window_size: None,
            http2_keep_alive_interval: None,
            http2_keep_alive_timeout: None,
            http2_keep_alive_while_idle: None,
            http2_max_header_list_size: None,
            http2_adaptive_window: true,
            tcp_keepalive: None,
            tcp_nodelay: true,
        }
    }
}

/// A client transport that connects to addresses of type
/// [`Transport::Address`].
///
/// Transports are registered in a [`TransportRegistry`] keyed by their address
/// type, and the channel selects the transport for a subchannel based on the
/// concrete type of the subchannel's address.
#[trait_variant::make(Send)]
pub(crate) trait Transport: Sync {
    /// The concrete address type this transport connects to.
    type Address: Address;
    type Service: Invoke + 'static;

    async fn connect(
        &self,
        address: &Self::Address,
        runtime: GrpcRuntime,
        security_opts: &SecurityOpts,
        opts: &TransportOptions,
    ) -> Result<
        (
            Self::Service,
            ConnectionInfo,
            oneshot::Receiver<Result<(), String>>,
        ),
        String,
    >;
}

/// A dyn-compatible version of [`Transport`].
///
/// To erase a [`Transport`], use [`ArcTransport::new`].
#[async_trait]
trait DynTransport: Send + Sync {
    async fn dyn_connect(
        &self,
        address: &ArcAddress,
        runtime: GrpcRuntime,
        security_opts: &SecurityOpts,
        opts: &TransportOptions,
    ) -> Result<
        (
            BoxInvoker,
            ConnectionInfo,
            oneshot::Receiver<Result<(), String>>,
        ),
        String,
    >;
}

/// Every [`Transport`] is a [`DynTransport`]; the connections it returns are
/// type-erased into [`BoxInvoker`]s.
#[async_trait]
impl<T: Transport> DynTransport for T {
    async fn dyn_connect(
        &self,
        address: &ArcAddress,
        runtime: GrpcRuntime,
        security_opts: &SecurityOpts,
        opts: &TransportOptions,
    ) -> Result<
        (
            BoxInvoker,
            ConnectionInfo,
            oneshot::Receiver<Result<(), String>>,
        ),
        String,
    > {
        let address = address.downcast_ref::<T::Address>().ok_or_else(|| {
            format!(
                "transport for {} cannot connect to address {address:?}",
                std::any::type_name::<T::Address>()
            )
        })?;
        let (i, sc, rx) = self.connect(address, runtime, security_opts, opts).await?;
        Ok((BoxInvoker::new(i), sc, rx))
    }
}

/// A type-erased, cloneable [`Transport`] whose connections are
/// [`BoxInvoker`]s.
///
/// Cheap to clone; clones share the same underlying transport.
#[derive(Clone)]
pub(crate) struct ArcTransport(Arc<dyn DynTransport>);

impl ArcTransport {
    /// Wraps `transport` in an `ArcTransport`.  The connections it returns are
    /// type-erased into [`BoxInvoker`]s.
    pub(crate) fn new<T: Transport + 'static>(transport: T) -> Self {
        Self(Arc::new(transport))
    }
}

impl Debug for ArcTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ArcTransport").finish_non_exhaustive()
    }
}

impl ArcTransport {
    /// Returns an `ArcTransport` whose connection attempts always fail with
    /// `err`.  Used when no transport is available for an address, so that
    /// its subchannel reports TRANSIENT_FAILURE instead of panicking.
    pub(crate) fn failing(err: String) -> Self {
        Self(Arc::new(FailingTransport(err)))
    }

    /// Connects to `address`, which must be of the wrapped transport's
    /// [`Transport::Address`] type.
    pub(crate) async fn connect(
        &self,
        address: &ArcAddress,
        runtime: GrpcRuntime,
        security_opts: &SecurityOpts,
        opts: &TransportOptions,
    ) -> Result<
        (
            BoxInvoker,
            ConnectionInfo,
            oneshot::Receiver<Result<(), String>>,
        ),
        String,
    > {
        self.0
            .dyn_connect(address, runtime, security_opts, opts)
            .await
    }
}

/// A [`DynTransport`] whose connection attempts always fail.
struct FailingTransport(String);

#[async_trait]
impl DynTransport for FailingTransport {
    async fn dyn_connect(
        &self,
        _address: &ArcAddress,
        _runtime: GrpcRuntime,
        _security_opts: &SecurityOpts,
        _opts: &TransportOptions,
    ) -> Result<
        (
            BoxInvoker,
            ConnectionInfo,
            oneshot::Receiver<Result<(), String>>,
        ),
        String,
    > {
        Err(self.0.clone())
    }
}

#[derive(Clone)]
pub(crate) struct SecurityOpts {
    pub(crate) credentials: Arc<dyn ChannelCredentials>,
    pub(crate) authority: Authority,
    pub(crate) handshake_info: ClientHandshakeInfo,
}
