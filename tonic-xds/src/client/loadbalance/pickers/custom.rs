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

use std::fmt;
use std::sync::Arc;

use http::{Extensions, HeaderMap, Request};
use indexmap::IndexMap;

use super::ChannelPicker;
use crate::EndpointAddress;
use crate::client::route::RouteDecision;

/// A healthy EDS cluster member, whether or not its connection is ready.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WeightedEndpoint {
    /// Primary endpoint address.
    pub address: EndpointAddress,
    /// EDS endpoint weight (defaults to one); does not include locality weight.
    pub weight: u32,
}

/// Request metadata for a single endpoint-picking attempt.
#[derive(Debug)]
pub struct PickContext<'a> {
    headers: &'a HeaderMap,
    extensions: &'a Extensions,
}

impl<'a> PickContext<'a> {
    /// Headers on this attempt.
    pub fn headers(&self) -> &'a HeaderMap {
        self.headers
    }

    /// Extensions on this attempt.
    pub fn extensions(&self) -> &'a Extensions {
        self.extensions
    }

    /// Hash computed by the matched route's hash policies, if any.
    pub fn request_hash(&self) -> Option<u64> {
        self.extensions.get::<RouteDecision>()?.request_hash
    }
}

trait ReadySet {
    fn len(&self) -> usize;
    fn contains(&self, address: &EndpointAddress) -> bool;
    fn address_at(&self, index: usize) -> &EndpointAddress;
}

impl<S> ReadySet for IndexMap<EndpointAddress, S> {
    fn len(&self) -> usize {
        self.len()
    }

    fn contains(&self, address: &EndpointAddress) -> bool {
        self.contains_key(address)
    }

    fn address_at(&self, index: usize) -> &EndpointAddress {
        self.get_index(index).expect("index within ready set").0
    }
}

/// Borrowed view of the endpoints available for this pick. Its order is unspecified.
pub struct ReadyEndpoints<'a> {
    set: &'a dyn ReadySet,
}

impl<'a> ReadyEndpoints<'a> {
    /// Whether this address can serve the attempt.
    pub fn contains(&self, address: &EndpointAddress) -> bool {
        self.set.contains(address)
    }

    /// Number of ready endpoints.
    pub fn len(&self) -> usize {
        self.set.len()
    }

    /// Whether there are no ready endpoints.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Iterates over ready addresses without allocating or cloning them.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = &'a EndpointAddress> + use<'a> {
        let set = self.set;
        (0..set.len()).map(move |i| set.address_at(i))
    }
}

impl fmt::Debug for ReadyEndpoints<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_set().entries(self.iter()).finish()
    }
}

/// How the load balancer should handle this attempt.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum PickDecision {
    /// Use this address. If it is not ready, fail the attempt as unavailable.
    Endpoint(EndpointAddress),
    /// Delegate this attempt to the cluster's current CDS load-balancing policy.
    Fallback,
    /// Fail this attempt as unavailable without picking another endpoint.
    Unavailable,
}

/// Selects endpoints for one cluster. Callbacks run inline and should not block.
pub trait EndpointPicker: Send + Sync + 'static {
    /// Selects from the currently ready endpoints for one request attempt.
    fn pick(&self, ctx: &PickContext<'_>, ready: &ReadyEndpoints<'_>) -> PickDecision;

    /// Receives the full healthy EDS membership when addresses or weights change.
    /// Connection readiness and ejection do not affect this list.
    fn on_members_changed(&self, _members: &[WeightedEndpoint]) {}
}

/// Creates an optional custom picker when a cluster channel is built.
pub trait EndpointPickerFactory: Send + Sync + 'static {
    /// Returns `None` to use only the built-in policy for this cluster.
    fn create(&self, cluster_name: &str) -> Option<Arc<dyn EndpointPicker>>;
}

impl<F> EndpointPickerFactory for F
where
    F: Fn(&str) -> Option<Arc<dyn EndpointPicker>> + Send + Sync + 'static,
{
    fn create(&self, cluster_name: &str) -> Option<Arc<dyn EndpointPicker>> {
        self(cluster_name)
    }
}

pub(crate) struct CustomPicker<P> {
    pub(crate) picker: Arc<dyn EndpointPicker>,
    pub(crate) fallback: P,
}

impl<S, B, P: ChannelPicker<S, Request<B>>> ChannelPicker<S, Request<B>> for CustomPicker<P> {
    fn pick<'a>(&self, req: &Request<B>, ready: &'a IndexMap<EndpointAddress, S>) -> Option<&'a S> {
        let ctx = PickContext {
            headers: req.headers(),
            extensions: req.extensions(),
        };
        match self.picker.pick(&ctx, &ReadyEndpoints { set: ready }) {
            PickDecision::Endpoint(addr) => ready.get(&addr),
            PickDecision::Fallback => self.fallback.pick(req, ready),
            PickDecision::Unavailable => None,
        }
    }

    fn on_members_changed(&self, members: &IndexMap<EndpointAddress, u32>) {
        self.fallback.on_members_changed(members);
        let weighted: Vec<_> = members
            .iter()
            .map(|(addr, &weight)| WeightedEndpoint {
                address: addr.clone(),
                weight,
            })
            .collect();
        self.picker.on_members_changed(&weighted);
    }
}
