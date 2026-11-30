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

//! The pre-LB interceptor: a per-attempt hook between the retry layer and the
//! routed cluster's load balancer, run by
//! [`XdsLbService`](crate::client::lb::XdsLbService).

use std::sync::Arc;

use http::{Request, Response};
use tonic::body::Body as TonicBody;
use tower::BoxError;

use crate::client::endpoint::ClusterConfig;
use crate::common::async_util::BoxFuture;
#[cfg(feature = "_tls-any")]
use crate::xds::cert_provider::CertProviderRegistry;
use crate::xds::resource::ClusterResource;

/// Per-attempt hook invoked after routing and retry, before the routed
/// cluster's load balancer.
///
/// Installed via [`XdsChannelBuilder::with_pre_lb_interceptor`]. Runs inline
/// (do not block) whenever routing and the cluster's CDS resource resolved,
/// including when only EDS failed; skipped on routing or CDS failure.
/// Closures matching [`on_attempt`](Self::on_attempt) implement this trait
/// (annotate the `&RoutedCluster` argument).
///
/// [`XdsChannelBuilder::with_pre_lb_interceptor`]: crate::XdsChannelBuilder::with_pre_lb_interceptor
pub trait PreLbInterceptor<ReqBody = TonicBody, ResBody = TonicBody>:
    Send + Sync + 'static
{
    /// Handles an attempt routed to `cluster`.
    fn on_attempt(
        &self,
        request: Request<ReqBody>,
        cluster: &RoutedCluster,
    ) -> PreLbAction<ReqBody, ResBody>;
}

impl<F, ReqBody, ResBody> PreLbInterceptor<ReqBody, ResBody> for F
where
    F: Fn(Request<ReqBody>, &RoutedCluster) -> PreLbAction<ReqBody, ResBody>
        + Send
        + Sync
        + 'static,
{
    fn on_attempt(
        &self,
        request: Request<ReqBody>,
        cluster: &RoutedCluster,
    ) -> PreLbAction<ReqBody, ResBody> {
        self(request, cluster)
    }
}

/// Action returned by a [`PreLbInterceptor`] for an attempt.
// Boxing the request would allocate on every attempt.
#[allow(clippy::large_enum_variant)]
#[non_exhaustive]
pub enum PreLbAction<ReqBody = TonicBody, ResBody = TonicBody> {
    /// Forward the (possibly modified) request to the routed cluster's load
    /// balancer.
    Continue(Request<ReqBody>),
    /// Complete the attempt with this future, bypassing the cluster's load
    /// balancer, outlier detection, circuit breaking, and load tracking.
    ///
    /// Must be cancel-safe (dropped if the call deadline expires); the retry
    /// layer treats its result like a load-balanced attempt.
    Override(BoxFuture<Result<Response<ResBody>, BoxError>>),
}

impl<ReqBody, ResBody> std::fmt::Debug for PreLbAction<ReqBody, ResBody> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Continue(_) => f.write_str("Continue(..)"),
            Self::Override(_) => f.write_str("Override(..)"),
        }
    }
}

/// Cluster an attempt was routed to, with the CDS config from the routing
/// snapshot that selected the route.
///
/// Cloning is cheap and keeps that snapshot's config, so callers reusing
/// connections across attempts can retain a clone and compare `config().tls()`
/// to detect TLS changes via a fast pointer check until the next CDS update.
#[derive(Clone)]
pub struct RoutedCluster {
    resource: Arc<ClusterResource>,
    #[cfg(feature = "_tls-any")]
    cert_provider_registry: Arc<CertProviderRegistry>,
}

impl RoutedCluster {
    /// The cluster name.
    pub fn name(&self) -> &str {
        &self.resource.name
    }

    /// The cluster's CDS config, including its TLS settings under a TLS
    /// feature.
    pub fn config(&self) -> ClusterConfig<'_> {
        ClusterConfig::from_resource(
            &self.resource,
            #[cfg(feature = "_tls-any")]
            &self.cert_provider_registry,
        )
    }
}

impl std::fmt::Debug for RoutedCluster {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RoutedCluster")
            .field("name", &self.name())
            .finish_non_exhaustive()
    }
}

/// An installed [`PreLbInterceptor`], with what the LB stage needs to build
/// its [`RoutedCluster`] argument.
pub(crate) struct PreLbHook<ReqBody, ResBody> {
    interceptor: Arc<dyn PreLbInterceptor<ReqBody, ResBody>>,
    #[cfg(feature = "_tls-any")]
    cert_provider_registry: Arc<CertProviderRegistry>,
}

impl<ReqBody: 'static, ResBody: 'static> PreLbHook<ReqBody, ResBody> {
    pub(crate) fn new(
        interceptor: Arc<dyn PreLbInterceptor<ReqBody, ResBody>>,
        #[cfg(feature = "_tls-any")] cert_provider_registry: Arc<CertProviderRegistry>,
    ) -> Self {
        Self {
            interceptor,
            #[cfg(feature = "_tls-any")]
            cert_provider_registry,
        }
    }

    /// The [`RoutedCluster`] for a decision's CDS resource.
    pub(crate) fn routed_cluster(&self, resource: Arc<ClusterResource>) -> RoutedCluster {
        RoutedCluster {
            resource,
            #[cfg(feature = "_tls-any")]
            cert_provider_registry: Arc::clone(&self.cert_provider_registry),
        }
    }

    pub(crate) fn on_attempt(
        &self,
        request: Request<ReqBody>,
        cluster: &RoutedCluster,
    ) -> PreLbAction<ReqBody, ResBody> {
        self.interceptor.on_attempt(request, cluster)
    }

    /// A hook with an empty cert-provider registry.
    #[cfg(test)]
    pub(crate) fn for_test(interceptor: impl PreLbInterceptor<ReqBody, ResBody>) -> Self {
        Self::new(
            Arc::new(interceptor),
            #[cfg(feature = "_tls-any")]
            Arc::new(
                CertProviderRegistry::from_bootstrap(&Default::default(), Default::default())
                    .unwrap(),
            ),
        )
    }
}
