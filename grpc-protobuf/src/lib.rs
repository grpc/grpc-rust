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

//! Protobuf integration for the [`grpc`] crate.
//!
//! These types are generally created by the generated code produced by
//! [`protoc-gen-grpc-rust`](https://docs.rs/protoc-gen-grpc-rust).  See our
//! [Quick Start Guide](docs/languages/rust/quickstart/) for more information.
//!
//! # Modules
//!
//! * [`client`] - Client-side types and call builders for RPCs.
//! * [`server`] - Server-side types, handler traits, and adapters for RPCs.

use std::marker::PhantomData;

use bytes::Buf;
use bytes::Bytes;
use grpc::core::DowncastSlot;
use grpc::core::RecvMessage;
use grpc::core::SendMessage;
use grpc::core::ViewKind;
use protobuf::AsMut;
use protobuf::AsView;
use protobuf::ClearAndParse;
use protobuf::MutProxied;
use protobuf::Proxied;
use protobuf::Serialize;

pub mod client;
pub mod server;
mod status;
mod trailers_conv;
pub use status::*;

/// Implements [`SendMessage`] for protobuf message views.
pub struct ProtoSendMessage<'a, V: Proxied>(V::View<'a>);

impl<'a, V: Proxied> ProtoSendMessage<'a, V> {
    pub fn from_view(provider: &'a impl AsView<Proxied = V>) -> Self {
        Self(provider.as_view())
    }
}

impl<'a, V> SendMessage for ProtoSendMessage<'a, V>
where
    V: Proxied,
    V::View<'a>: Serialize + Send + Sync,
{
    fn encode(&self) -> Result<Box<dyn Buf + Send + Sync>, String> {
        Ok(Box::new(Bytes::from(
            self.0.serialize().map_err(|e| e.to_string())?,
        )))
    }

    fn downcast_into<'b>(&'b self, slot: DowncastSlot<'_, 'b>) {
        slot.fill::<ProtoView<V>>(self.0.as_view());
    }
}

/// A marker [`ViewKind`] for downcasting a [`SendMessage`] containing a
/// protobuf message of type `M` to a view of that message, `M::View<'_>`.
///
/// This type is only used as a type parameter; it is never constructed.
///
/// # Examples
///
/// ```
/// # use grpc::core::SendMessage;
/// # use grpc_protobuf::{ProtoSendMessage, ProtoView};
/// # use protobuf_well_known_types::Any;
/// #
/// # let mut any = Any::new();
/// # any.set_type_url("example.com/Foo");
/// # let send_msg = ProtoSendMessage::from_view(&any);
/// // E.g. in a client interceptor's `SendStream::send`, given
/// // `msg: &dyn SendMessage`:
/// # let msg: &dyn SendMessage = &send_msg;
/// # assert!(msg.downcast::<ProtoView<Any>>().is_some());
/// if let Some(view) = msg.downcast::<ProtoView<Any>>() {
///     assert_eq!(view.type_url().to_string(), "example.com/Foo");
/// }
/// ```
#[derive(Debug)]
pub struct ProtoView<M>(PhantomData<M>);

impl<M: Proxied> ViewKind for ProtoView<M> {
    type View<'a> = M::View<'a>;
}

/// Implements [`RecvMessage`] for protobuf message mutable views.
pub struct ProtoRecvMessage<'a, M: MutProxied>(M::Mut<'a>);

impl<'a, M: MutProxied> ProtoRecvMessage<'a, M> {
    pub fn from_mut(provider: &'a mut impl AsMut<MutProxied = M>) -> Self {
        Self(provider.as_mut())
    }
}

impl<'a, M> RecvMessage for ProtoRecvMessage<'a, M>
where
    M: MutProxied,
    M::Mut<'a>: Send + Sync + ClearAndParse,
{
    fn decode(&mut self, buf: &mut dyn Buf) -> Result<(), String> {
        let len = buf.remaining();

        if buf.chunk().len() == len {
            self.0
                .clear_and_parse(buf.chunk())
                .map_err(|e| e.to_string())?;
        } else {
            let mut temp_vec = vec![0u8; len];
            buf.copy_to_slice(&mut temp_vec);
            self.0
                .clear_and_parse(&temp_vec)
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    fn downcast_into<'b>(&'b mut self, slot: DowncastSlot<'_, 'b>) {
        slot.fill::<ProtoMut<M>>(self.0.as_mut());
    }
}

/// A marker [`ViewKind`] for downcasting a [`RecvMessage`] containing a
/// protobuf message of type `M` to a mutable view of that message,
/// `M::Mut<'_>`.
///
/// This type is only used as a type parameter; it is never constructed.
///
/// # Examples
///
/// ```
/// # use grpc::core::RecvMessage;
/// # use grpc_protobuf::{ProtoMut, ProtoRecvMessage};
/// # use protobuf_well_known_types::Any;
/// #
/// # let mut any = Any::new();
/// # let mut recv_msg = ProtoRecvMessage::from_mut(&mut any);
/// // E.g. in a client interceptor's `RecvStream::recv`, after a message is
/// // received into `msg: &mut dyn RecvMessage`:
/// # let msg: &mut dyn RecvMessage = &mut recv_msg;
/// if let Some(mut view) = msg.downcast::<ProtoMut<Any>>() {
///     view.set_type_url("example.com/Modified");
/// }
/// # assert_eq!(any.type_url().to_string(), "example.com/Modified");
/// ```
#[derive(Debug)]
pub struct ProtoMut<M>(PhantomData<M>);

impl<M: MutProxied> ViewKind for ProtoMut<M> {
    type View<'a> = M::Mut<'a>;
}

mod private {
    pub struct Internal;
}

/// A helper trait to enforce and explicitly bound a [`Future`] as [`Send`].
///
/// This trait provides a mechanism to work around specific Rust compiler
/// limitations and bugs where the compiler's borrow checker or drop analysis
/// conservatively concludes that an `async` block is `!Send` (not safe to send
/// across threads),
/// even when it logically should be.
///
/// # Problem Context
///
/// As detailed in issues [#64552], [#102211], and [#96865], there are scenarios
/// where:
/// * An `async` function captures a reference to a type that is `!Sync`.
/// * A variable is dropped before an `.await` point, but the compiler's liveness
///   analysis incorrectly believes it is held across the await.
/// * Complex control flow confuses the auto-trait deduction for `Send`.
///
/// These scenarios often result in obscure error messages when trying to spawn
/// the future on an executor (like `tokio::spawn`), claiming the future is not
/// `Send`.
///
/// # The Solution
///
/// The `make_send()` method acts as an identity function (a no-op at runtime) but
/// performs two critical compile-time tasks:
///
/// 1.  **Explicit Assertion:** It requires `Self` to implement `Send` at the
///     call site. This moves the error message from the deep internals of an
///     executor's spawn function to the specific line where the future is created,
///     making debugging significantly easier.
/// 2.  **Type Erasure / Coercion:** By returning `impl Future<...> + Send`, it
///     creates an opaque type boundary. This can sometimes help the compiler's
///     trait solver "lock in" the `Send` guarantee and disregard phantom lifetime
///     issues that might otherwise propagate.
///
/// [#64552]: https://github.com/rust-lang/rust/issues/64552
/// [#102211]: https://github.com/rust-lang/rust/issues/102211
/// [#96865]: https://github.com/rust-lang/rust/issues/96865
/// [`Future`]: core::future::Future
/// [`Send`]: core::marker::Send
// TODO: delete this type once MSRV is v1.92.
trait SendFuture: Future {
    /// Consumes the future and returns it as an opaque type that is guaranteed
    /// to be [`Send`].
    ///
    /// This is a zero-cost abstraction (it simply returns `self`) used primarily
    /// to help the compiler resolve auto-traits or to produce better error
    /// diagnostics.
    fn make_send(self) -> impl Future<Output = Self::Output> + Send
    where
        Self: Sized + Send,
    {
        self
    }
}

impl<T: Future> SendFuture for T {}

#[cfg(test)]
mod downcast_tests {
    use grpc::core::RecvMessage;
    use grpc::core::SendMessage;
    use protobuf::proto;
    use protobuf_well_known_types::Any;
    use protobuf_well_known_types::Duration;

    use super::*;

    #[test]
    fn send_message_downcasts_to_view() {
        let any = proto!(Any {
            type_url: "example.com/Foo",
            value: b"payload".to_vec(),
        });
        let send_msg = ProtoSendMessage::from_view(&any);
        let msg: &dyn SendMessage = &send_msg;

        let view = msg.downcast::<ProtoView<Any>>().unwrap();
        assert_eq!(view.type_url().to_string(), "example.com/Foo");
        assert_eq!(view.value(), b"payload");
    }

    #[test]
    fn send_message_wrong_type_is_none() {
        let any = Any::new();
        let send_msg = ProtoSendMessage::from_view(&any);
        let msg: &dyn SendMessage = &send_msg;

        assert!(msg.downcast::<ProtoView<Duration>>().is_none());
        // A mutable view of the right message type is a different marker.
        assert!(msg.downcast::<ProtoMut<Any>>().is_none());
    }

    #[test]
    fn recv_message_downcasts_to_mut_and_writes_through() {
        let mut any = Any::new();
        {
            let mut recv_msg = ProtoRecvMessage::from_mut(&mut any);
            let msg: &mut dyn RecvMessage = &mut recv_msg;
            msg.decode(&mut Bytes::from(
                proto!(Any {
                    type_url: "decoded"
                })
                .serialize()
                .unwrap(),
            ))
            .unwrap();

            let mut view = msg.downcast::<ProtoMut<Any>>().unwrap();
            assert_eq!(view.type_url().to_string(), "decoded");
            view.set_type_url("modified");
        }
        assert_eq!(any.type_url().to_string(), "modified");
    }

    #[test]
    fn recv_message_wrong_type_is_none() {
        let mut any = Any::new();
        let mut recv_msg = ProtoRecvMessage::from_mut(&mut any);
        let msg: &mut dyn RecvMessage = &mut recv_msg;

        assert!(msg.downcast::<ProtoMut<Duration>>().is_none());
        assert!(msg.downcast::<ProtoView<Any>>().is_none());
    }
}
