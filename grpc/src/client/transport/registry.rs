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

use std::any::TypeId;
use std::collections::HashMap;
use std::fmt::Debug;
use std::sync::Arc;
use std::sync::LazyLock;
use std::sync::Mutex;

use crate::client::transport::ArcTransport;
use crate::client::transport::Transport;
use crate::core::ArcAddress;

/// A registry to store and retrieve transports.  Transports are indexed by
/// the address type they are intended to handle.
#[derive(Default, Clone)]
pub(crate) struct TransportRegistry {
    inner: Arc<Mutex<HashMap<TypeId, (&'static str, ArcTransport)>>>,
}

impl Debug for TransportRegistry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let m = self.inner.lock().unwrap();
        for (name, _) in m.values() {
            write!(f, "k: {name:?}")?;
        }
        Ok(())
    }
}

impl TransportRegistry {
    /// Construct an empty name resolver registry.
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// Registers `transport` for addresses of type `T::Address`, replacing any
    /// transport previously registered for that type.
    pub(crate) fn add_transport<T>(&self, transport: T)
    where
        T: Transport + 'static,
    {
        self.inner.lock().unwrap().insert(
            TypeId::of::<T::Address>(),
            (
                std::any::type_name::<T::Address>(),
                ArcTransport::new(transport),
            ),
        );
    }

    /// Retrieve a name resolver from the registry, or None if not found.
    pub(crate) fn get_transport(&self, address: &ArcAddress) -> Result<ArcTransport, String> {
        self.inner
            .lock()
            .unwrap()
            .get(&address.address_type_id())
            .map(|(_, t)| t.clone())
            .ok_or_else(|| format!("no transport found for address {address:?}"))
    }
}

/// The registry used if a local registry is not provided to a channel or if it
/// does not exist in the local registry.
pub(crate) static GLOBAL_TRANSPORT_REGISTRY: LazyLock<TransportRegistry> = LazyLock::new(|| {
    let registry = TransportRegistry::new();
    super::tonic::reg(&registry);
    registry
});
