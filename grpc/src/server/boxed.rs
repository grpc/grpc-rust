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

//! Type-erased versions of the server's traits which are not dyn compatible.

use std::any::Any;
use std::any::TypeId;
use std::fmt::Debug;
use std::sync::Arc;

use crate::async_trait;
use crate::core::RecvMessage;
use crate::core::StreamEnded;
use crate::core::StreamError;
use crate::send_future::SendFuture as _;
use crate::server::CallOptions;
use crate::server::Handle;
use crate::server::RecvStream;
use crate::server::RequestHeaders;
use crate::server::ResponseStreamItem;
use crate::server::SendOptions;
use crate::server::SendStream;
use crate::server::Trailers;

/// A dyn-compatible version of [`Handle`].
///
/// To erase a [`Handle`], use [`ArcHandler::new`].
#[async_trait]
trait DynHandle: Send + Sync {
    /// A dynamic version of [`Handle::handle`].
    async fn dyn_handle(
        &self,
        headers: RequestHeaders,
        options: CallOptions,
        tx: RefSendStream<'_>,
        rx: BoxRecvStream,
    ) -> Trailers;
}

/// Every [`Handle`] is a [`DynHandle`], so an `Arc` of one can be converted
/// into an [`ArcHandler`] without allocating.
#[async_trait]
impl<H: Handle> DynHandle for H {
    async fn dyn_handle(
        &self,
        headers: RequestHeaders,
        options: CallOptions,
        mut tx: RefSendStream<'_>,
        rx: BoxRecvStream,
    ) -> Trailers {
        self.handle(headers, options, &mut tx, rx).make_send().await
    }
}

/// A type-erased, cloneable [`Handle`] implementation.
///
/// The [`SendStream`] passed to [`ArcHandler::handle`] is passed to the wrapped
/// handler as a [`RefSendStream`], and the [`RecvStream`] is passed as a
/// [`BoxRecvStream`].
#[derive(Clone)]
pub struct ArcHandler(Arc<dyn DynHandle>);

impl ArcHandler {
    /// Wraps `handler` in an `ArcHandler`.  If `handler` is already an
    /// `ArcHandler`, it is returned as-is rather than wrapped again.
    ///
    /// To convert an existing `Arc` without allocating, use
    /// [`ArcHandler::from_arc`].
    pub fn new<H: Handle + 'static>(handler: H) -> Self {
        // Both type IDs are known at compile time, so this check is free in
        // optimized builds.
        if TypeId::of::<H>() == TypeId::of::<Self>() {
            return take_as::<H, Self>(handler);
        }
        Self(Arc::new(handler))
    }

    /// Converts a shared `handler` into an `ArcHandler` without allocating.
    pub fn from_arc<H: Handle + 'static>(handler: Arc<H>) -> Self {
        Self(handler)
    }
}

impl Debug for ArcHandler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ArcHandler").finish_non_exhaustive()
    }
}

impl Handle for ArcHandler {
    async fn handle(
        &self,
        headers: RequestHeaders,
        options: CallOptions,
        tx: &mut impl SendStream,
        rx: impl RecvStream + 'static,
    ) -> Trailers {
        self.0
            .dyn_handle(
                headers,
                options,
                RefSendStream::new(tx),
                BoxRecvStream::new(rx),
            )
            .await
    }
}

/// A dyn-compatible version of [`SendStream`].
#[async_trait]
trait DynSendStream: Send {
    async fn dyn_send(
        &mut self,
        item: ResponseStreamItem<'_>,
        options: SendOptions,
    ) -> Result<(), StreamEnded>;
}

#[async_trait]
impl<S: SendStream> DynSendStream for S {
    async fn dyn_send(
        &mut self,
        item: ResponseStreamItem<'_>,
        options: SendOptions,
    ) -> Result<(), StreamEnded> {
        self.send(item, options).await
    }
}

/// A type-erased mutable reference to a [`SendStream`].
///
/// Since a [`Handle`]'s send stream is borrowed for the duration of the RPC,
/// this type erases the stream without allocating.
pub struct RefSendStream<'a>(&'a mut dyn DynSendStream);

impl<'a> RefSendStream<'a> {
    /// Erases the type of the borrowed `stream`.
    pub fn new<S: SendStream + 'a>(stream: &'a mut S) -> Self {
        Self(stream)
    }
}

impl Debug for RefSendStream<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RefSendStream").finish_non_exhaustive()
    }
}

impl SendStream for RefSendStream<'_> {
    async fn send(
        &mut self,
        item: ResponseStreamItem<'_>,
        options: SendOptions,
    ) -> Result<(), StreamEnded> {
        self.0.dyn_send(item, options).await
    }
}

/// A dyn-compatible version of [`RecvStream`].
#[async_trait]
trait DynRecvStream: Send {
    async fn dyn_recv(&mut self, msg: &mut dyn RecvMessage) -> Option<Result<(), StreamError>>;
}

#[async_trait]
impl<R: RecvStream> DynRecvStream for R {
    async fn dyn_recv(&mut self, msg: &mut dyn RecvMessage) -> Option<Result<(), StreamError>> {
        self.recv(msg).await
    }
}

/// A type-erased [`RecvStream`].
pub struct BoxRecvStream(Box<dyn DynRecvStream>);

impl BoxRecvStream {
    /// Wraps `stream` in a `BoxRecvStream`, boxing it.  If `stream` is already
    /// a `BoxRecvStream`, it is returned as-is rather than boxed again.
    pub fn new<R: RecvStream + 'static>(stream: R) -> Self {
        // Both type IDs are known at compile time, so this check is free in
        // optimized builds.
        if TypeId::of::<R>() == TypeId::of::<Self>() {
            return take_as::<R, Self>(stream);
        }
        Self(Box::new(stream))
    }
}

impl Debug for BoxRecvStream {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BoxRecvStream").finish_non_exhaustive()
    }
}

impl RecvStream for BoxRecvStream {
    async fn recv(&mut self, msg: &mut dyn RecvMessage) -> Option<Result<(), StreamError>> {
        self.0.dyn_recv(msg).await
    }
}

/// Moves `value` out as a `U`.  Panics unless `T` and `U` are the same type.
fn take_as<T: 'static, U: 'static>(value: T) -> U {
    let mut value = Some(value);
    (&mut value as &mut dyn Any)
        .downcast_mut::<Option<U>>()
        .and_then(Option::take)
        .expect("take_as called with different types")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::test_connection_info;

    struct NopRecvStream;

    impl RecvStream for NopRecvStream {
        async fn recv(&mut self, _msg: &mut dyn RecvMessage) -> Option<Result<(), StreamError>> {
            None
        }
    }

    struct NopSendStream;

    impl SendStream for NopSendStream {
        async fn send(
            &mut self,
            _item: ResponseStreamItem<'_>,
            _options: SendOptions,
        ) -> Result<(), StreamEnded> {
            Ok(())
        }
    }

    struct NopHandler;

    impl Handle for NopHandler {
        async fn handle(
            &self,
            _headers: RequestHeaders,
            _options: CallOptions,
            _tx: &mut impl SendStream,
            _rx: impl RecvStream + 'static,
        ) -> Trailers {
            Trailers::new(Ok(()))
        }
    }

    // Wrapping an already-boxed stream returns the same box rather than
    // boxing it again.
    #[test]
    fn box_recv_stream_new_does_not_rebox() {
        let rx = BoxRecvStream::new(NopRecvStream);
        let ptr = &*rx.0 as *const dyn DynRecvStream as *const ();
        let rx = BoxRecvStream::new(rx);
        assert_eq!(&*rx.0 as *const dyn DynRecvStream as *const (), ptr);
    }

    // Wrapping an existing `ArcHandler` returns it as-is rather than wrapping
    // it in another `Arc`.
    #[test]
    fn arc_handler_new_does_not_rewrap() {
        let handler = ArcHandler::new(NopHandler);
        let rewrapped = ArcHandler::new(handler.clone());
        assert!(Arc::ptr_eq(&handler.0, &rewrapped.0));
    }

    // Converting an existing `Arc` shares its allocation rather than
    // allocating a new one.
    #[test]
    fn arc_handler_from_arc_does_not_allocate() {
        let arc = Arc::new(NopHandler);
        let handler = ArcHandler::from_arc(arc.clone());
        assert_eq!(
            Arc::as_ptr(&handler.0) as *const (),
            Arc::as_ptr(&arc) as *const ()
        );
        assert_eq!(Arc::strong_count(&arc), 2);
    }

    // An `ArcHandler` calls through to the handler it wraps.
    #[tokio::test]
    async fn arc_handler_calls_wrapped_handler() {
        let handler = ArcHandler::new(NopHandler);
        let trailers = handler
            .handle(
                RequestHeaders::new("/svc/method", test_connection_info()),
                CallOptions::default(),
                &mut NopSendStream,
                NopRecvStream,
            )
            .await;
        assert!(trailers.status().is_ok());
    }
}
