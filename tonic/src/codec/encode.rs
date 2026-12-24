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

use super::compression::{
    CompressionEncoding, CompressionSettings, SingleMessageCompressionOverride, compress,
};
use super::{BufferSettings, DEFAULT_MAX_SEND_MESSAGE_SIZE, EncodeBuf, Encoder, HEADER_SIZE};
use crate::Status;
use bytes::{BufMut, Bytes, BytesMut};
#[cfg(feature = "h2")]
use h2::{Error as H2Error, Reason as H2Reason};
use http::HeaderMap;
use http_body::{Body, Frame};
use pin_project::pin_project;
use std::{
    pin::Pin,
    task::{Context, Poll, ready},
};
use tokio_stream::{Stream, StreamExt, adapters::Fuse};
use tokio_util::sync::{CancellationToken, WaitForCancellationFutureOwned};

/// Combinator for efficient encoding of messages into reasonably sized buffers.
/// EncodedBytes encodes ready messages from its delegate stream into a BytesMut,
/// splitting off and yielding a buffer when either:
///  * The delegate stream polls as not ready, or
///  * The encoded buffer surpasses YIELD_THRESHOLD.
#[pin_project(project = EncodedBytesProj)]
#[derive(Debug)]
struct EncodedBytes<T, U> {
    #[pin]
    source: Fuse<U>,
    encoder: T,
    compression_encoding: Option<CompressionEncoding>,
    max_message_size: Option<usize>,
    buf: BytesMut,
    uncompression_buf: BytesMut,
    error: Option<Status>,
    is_end_stream: bool,
}

impl<T: Encoder, U: Stream> EncodedBytes<T, U> {
    fn new(
        encoder: T,
        source: U,
        compression_encoding: Option<CompressionEncoding>,
        compression_override: SingleMessageCompressionOverride,
        max_message_size: Option<usize>,
    ) -> Self {
        let buffer_settings = encoder.buffer_settings();
        let buf = BytesMut::with_capacity(buffer_settings.buffer_size);

        let compression_encoding =
            if compression_override == SingleMessageCompressionOverride::Disable {
                None
            } else {
                compression_encoding
            };

        let uncompression_buf = if compression_encoding.is_some() {
            BytesMut::with_capacity(buffer_settings.buffer_size)
        } else {
            BytesMut::new()
        };

        Self {
            source: source.fuse(),
            encoder,
            compression_encoding,
            max_message_size,
            buf,
            uncompression_buf,
            error: None,
            is_end_stream: false,
        }
    }
}

impl<T, U> Stream for EncodedBytes<T, U>
where
    T: Encoder<Error = Status>,
    U: Stream<Item = Result<T::Item, Status>>,
{
    type Item = Result<Bytes, Status>;

    fn poll_next(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        let EncodedBytesProj {
            mut source,
            encoder,
            compression_encoding,
            max_message_size,
            buf,
            uncompression_buf,
            error,
            is_end_stream,
        } = self.project();
        let buffer_settings = encoder.buffer_settings();

        if let Some(status) = error.take() {
            return Poll::Ready(Some(Err(status)));
        }

        loop {
            match source.as_mut().poll_next(cx) {
                Poll::Pending if buf.is_empty() => {
                    return Poll::Pending;
                }
                Poll::Ready(None) if buf.is_empty() => {
                    *is_end_stream = true;
                    return Poll::Ready(None);
                }
                Poll::Ready(None) => {
                    *is_end_stream = true;
                    return Poll::Ready(Some(Ok(buf.split_to(buf.len()).freeze())));
                }
                Poll::Pending => {
                    return Poll::Ready(Some(Ok(buf.split_to(buf.len()).freeze())));
                }
                Poll::Ready(Some(Ok(item))) => {
                    if let Err(status) = encode_item(
                        encoder,
                        buf,
                        uncompression_buf,
                        *compression_encoding,
                        *max_message_size,
                        buffer_settings,
                        item,
                    ) {
                        return Poll::Ready(Some(Err(status)));
                    }

                    if buf.len() >= buffer_settings.yield_threshold {
                        return Poll::Ready(Some(Ok(buf.split_to(buf.len()).freeze())));
                    }
                }
                Poll::Ready(Some(Err(status))) => {
                    if buf.is_empty() {
                        return Poll::Ready(Some(Err(status)));
                    }
                    *error = Some(status);
                    return Poll::Ready(Some(Ok(buf.split_to(buf.len()).freeze())));
                }
            }
        }
    }
}

fn encode_item<T>(
    encoder: &mut T,
    buf: &mut BytesMut,
    uncompression_buf: &mut BytesMut,
    compression_encoding: Option<CompressionEncoding>,
    max_message_size: Option<usize>,
    buffer_settings: BufferSettings,
    item: T::Item,
) -> Result<(), Status>
where
    T: Encoder<Error = Status>,
{
    let offset = buf.len();

    buf.reserve(HEADER_SIZE);
    buf.put_slice(&[0u8; HEADER_SIZE]);

    if let Some(encoding) = compression_encoding {
        uncompression_buf.clear();

        encoder
            .encode(item, &mut EncodeBuf::new(uncompression_buf))
            .map_err(|err| Status::internal(format!("Error encoding: {err}")))?;

        let uncompressed_len = uncompression_buf.len();

        compress(
            CompressionSettings {
                encoding,
                buffer_growth_interval: buffer_settings.buffer_size,
            },
            uncompression_buf,
            buf,
            uncompressed_len,
        )
        .map_err(|err| Status::internal(format!("Error compressing: {err}")))?;
    } else {
        encoder
            .encode(item, &mut EncodeBuf::new(buf))
            .map_err(|err| Status::internal(format!("Error encoding: {err}")))?;
    }

    // now that we know length, we can write the header
    finish_encoding(compression_encoding, max_message_size, &mut buf[offset..])
}

fn finish_encoding(
    compression_encoding: Option<CompressionEncoding>,
    max_message_size: Option<usize>,
    buf: &mut [u8],
) -> Result<(), Status> {
    let len = buf.len() - HEADER_SIZE;
    let limit = max_message_size.unwrap_or(DEFAULT_MAX_SEND_MESSAGE_SIZE);
    if len > limit {
        return Err(Status::out_of_range(format!(
            "Error, encoded message length too large: found {len} bytes, the limit is: {limit} bytes"
        )));
    }

    if len > u32::MAX as usize {
        return Err(Status::resource_exhausted(format!(
            "Cannot return body with more than 4GB of data but got {len} bytes"
        )));
    }
    {
        let mut buf = &mut buf[..HEADER_SIZE];
        buf.put_u8(compression_encoding.is_some() as u8);
        buf.put_u32(len as u32);
    }

    Ok(())
}

#[derive(Debug)]
enum Role {
    Client,
    Server,
}

/// A specialized implementation of [Body] for encoding [Result<Bytes, Status>].
#[pin_project]
#[derive(Debug)]
pub struct EncodeBody<T, U> {
    #[pin]
    inner: EncodedBytes<T, U>,
    state: EncodeState,
    #[pin]
    cancellation_fut: Option<WaitForCancellationFutureOwned>,
}

#[derive(Debug)]
struct EncodeState {
    error: Option<Status>,
    role: Role,
    is_end_stream: bool,
}

impl<T: Encoder, U: Stream> EncodeBody<T, U> {
    /// Turns a stream of grpc messages into [EncodeBody] which is used by grpc clients for
    /// turning the messages into http frames for sending over the network.
    pub fn new_client(
        encoder: T,
        source: U,
        compression_encoding: Option<CompressionEncoding>,
        max_message_size: Option<usize>,
    ) -> Self {
        Self::new_client_with_cancellation(
            encoder,
            source,
            compression_encoding,
            max_message_size,
            None,
        )
    }

    pub(crate) fn new_client_with_cancellation(
        encoder: T,
        source: U,
        compression_encoding: Option<CompressionEncoding>,
        max_message_size: Option<usize>,
        cancellation_token: Option<CancellationToken>,
    ) -> Self {
        let cancellation_fut = cancellation_token.map(|c| c.cancelled_owned());
        Self {
            inner: EncodedBytes::new(
                encoder,
                source,
                compression_encoding,
                SingleMessageCompressionOverride::default(),
                max_message_size,
            ),
            state: EncodeState {
                error: None,
                role: Role::Client,
                is_end_stream: false,
            },
            cancellation_fut,
        }
    }

    /// Turns a stream of grpc results (message or error status) into [EncodeBody] which is used by grpc
    /// servers for turning the messages into http frames for sending over the network.
    pub fn new_server(
        encoder: T,
        source: U,
        compression_encoding: Option<CompressionEncoding>,
        compression_override: SingleMessageCompressionOverride,
        max_message_size: Option<usize>,
    ) -> Self {
        Self {
            inner: EncodedBytes::new(
                encoder,
                source,
                compression_encoding,
                compression_override,
                max_message_size,
            ),
            state: EncodeState {
                error: None,
                role: Role::Server,
                is_end_stream: false,
            },
            cancellation_fut: None,
        }
    }
}

impl EncodeState {
    fn trailers(&mut self) -> Option<Result<HeaderMap, Status>> {
        match self.role {
            Role::Client => None,
            Role::Server => {
                if self.is_end_stream {
                    return None;
                }

                self.is_end_stream = true;
                let status = if let Some(status) = self.error.take() {
                    status
                } else {
                    Status::ok("")
                };
                Some(status.to_header_map())
            }
        }
    }
}

fn is_cancelled(
    cancellation_fut: Pin<&mut Option<WaitForCancellationFutureOwned>>,
    cx: &mut Context<'_>,
) -> bool {
    cancellation_fut
        .as_pin_mut()
        .is_some_and(|fut| fut.poll(cx).is_ready())
}

fn cancelled_status() -> Status {
    #[cfg_attr(not(feature = "h2"), allow(unused_mut))]
    let mut status = Status::cancelled("client cancelled");
    // h2 inspects the error's source chain to determine the RST code, so we
    // set it here.
    #[cfg(feature = "h2")]
    status.set_source(std::sync::Arc::new(H2Error::from(H2Reason::CANCEL)));
    status
}

impl<T, U> Body for EncodeBody<T, U>
where
    T: Encoder<Error = Status>,
    U: Stream<Item = Result<T::Item, Status>>,
{
    type Data = Bytes;
    type Error = Status;

    fn is_end_stream(&self) -> bool {
        self.state.is_end_stream
    }

    fn poll_frame(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Self::Data>, Self::Error>>> {
        let mut self_proj = self.project();

        if is_cancelled(self_proj.cancellation_fut.as_mut(), cx) {
            return Poll::Ready(Some(Err(cancelled_status())));
        }

        match ready!(self_proj.inner.as_mut().poll_next(cx)) {
            Some(Ok(d)) => {
                // hyper stops polling a body once it reports the end, so a
                // cancellation landing after the check above would go unseen.
                if matches!(self_proj.state.role, Role::Client)
                    && self_proj.inner.is_end_stream
                    && !is_cancelled(self_proj.cancellation_fut.as_mut(), cx)
                {
                    self_proj.state.is_end_stream = true;
                }
                Some(Ok(Frame::data(d))).into()
            }
            Some(Err(status)) => match self_proj.state.role {
                Role::Client => Some(Err(status)).into(),
                Role::Server => {
                    self_proj.state.is_end_stream = true;
                    Some(Ok(Frame::trailers(status.to_header_map()?))).into()
                }
            },
            // The request may have been cancelled after the check above and its
            // source then ended.  Ending the body here would end the stream
            // gracefully instead of resetting it.
            None if is_cancelled(self_proj.cancellation_fut.as_mut(), cx) => {
                Some(Err(cancelled_status())).into()
            }
            None => self_proj
                .state
                .trailers()
                .map(|t| t.map(Frame::trailers))
                .into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{panic::catch_unwind, pin::pin};

    struct PanickingEncoder;

    impl Encoder for PanickingEncoder {
        type Item = String;
        type Error = Status;

        fn encode(
            &mut self,
            _item: Self::Item,
            _dst: &mut EncodeBuf<'_>,
        ) -> Result<(), Self::Error> {
            panic!("encoder deliberate panic for testing exception safety");
        }
    }

    #[test]
    fn encode_item_exception_safety_on_panic() {
        let mut encoder = PanickingEncoder;
        let mut buf = BytesMut::new();
        let mut uncompression_buf = BytesMut::new();

        let result = catch_unwind(std::panic::AssertUnwindSafe(|| {
            encode_item(
                &mut encoder,
                &mut buf,
                &mut uncompression_buf,
                None,
                None,
                BufferSettings::default(),
                "test".to_string(),
            )
        }));

        assert!(result.is_err(), "Encoder panic should unwind correctly.");
        // Buffer must only contain initialized bytes (5 zero bytes written by put_slice).
        assert_eq!(
            buf.len(),
            HEADER_SIZE,
            "Buffer length should reflect reserved header bytes."
        );
        assert_eq!(
            &buf[..],
            &[0u8; HEADER_SIZE],
            "Buffer must contain only initialized zero bytes."
        );
    }

    struct BytesEncoder;

    impl Encoder for BytesEncoder {
        type Item = Bytes;
        type Error = Status;

        fn encode(&mut self, item: Self::Item, dst: &mut EncodeBuf<'_>) -> Result<(), Self::Error> {
            dst.put(item);
            Ok(())
        }
    }

    /// A request source that ends, first cancelling the request if `cancel` is
    /// set.  This is how a cancellation that races the end of the source looks
    /// to `poll_frame`: not cancelled when it checks, cancelled once the source
    /// has ended.
    struct EndingSource {
        cancel: Option<CancellationToken>,
    }

    impl Stream for EndingSource {
        type Item = Result<Bytes, Status>;

        fn poll_next(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Option<Self::Item>> {
            if let Some(token) = self.cancel.take() {
                token.cancel();
            }
            Poll::Ready(None)
        }
    }

    fn poll_ending_body(cancel: bool) -> Poll<Option<Result<Frame<Bytes>, Status>>> {
        let token = CancellationToken::new();
        let source = EndingSource {
            cancel: cancel.then(|| token.clone()),
        };
        let mut body = std::pin::pin!(EncodeBody::new_client_with_cancellation(
            BytesEncoder,
            source,
            None,
            None,
            Some(token),
        ));
        body.as_mut()
            .poll_frame(&mut Context::from_waker(std::task::Waker::noop()))
    }

    #[test]
    fn client_body_ends_when_source_ends() {
        assert!(matches!(poll_ending_body(false), Poll::Ready(None)));
    }

    #[test]
    fn client_body_fails_when_cancelled_as_source_ends() {
        let Poll::Ready(Some(Err(status))) = poll_ending_body(true) else {
            panic!("expected the body to fail");
        };
        assert_eq!(status.code(), crate::Code::Cancelled);
    }
    fn client_body<U>(source: U) -> EncodeBody<BytesEncoder, U>
    where
        U: Stream<Item = Result<Bytes, Status>>,
    {
        EncodeBody::new_client(BytesEncoder, source, None, None)
    }

    async fn next_frame<U>(
        body: &mut Pin<&mut EncodeBody<BytesEncoder, U>>,
    ) -> Option<Result<Frame<Bytes>, Status>>
    where
        U: Stream<Item = Result<Bytes, Status>>,
    {
        std::future::poll_fn(|cx| body.as_mut().poll_frame(cx)).await
    }

    // h2 exempts final DATA frames from its small-frame budget, so a unary
    // request that ends on a separate empty frame is charged for the message
    // frame and trips the budget under concurrency.
    #[tokio::test]
    async fn one_message_source_ends_on_the_message_frame() {
        let mut body = pin!(client_body(tokio_stream::once(Ok(Bytes::from_static(
            b"hi"
        )))));

        assert!(!body.is_end_stream(), "headers must not carry END_STREAM");

        let frame = next_frame(&mut body).await.unwrap().unwrap();
        assert!(frame.is_data());
        assert!(body.is_end_stream());

        assert!(next_frame(&mut body).await.is_none());
    }

    #[tokio::test]
    async fn pending_source_does_not_end_the_stream() {
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        let mut body = pin!(client_body(
            tokio_stream::wrappers::UnboundedReceiverStream::new(rx)
        ));

        tx.send(Ok(Bytes::from_static(b"one"))).unwrap();
        let frame = next_frame(&mut body).await.unwrap().unwrap();
        assert!(frame.is_data());
        assert!(!body.is_end_stream(), "more messages may still arrive");

        tx.send(Ok(Bytes::from_static(b"two"))).unwrap();
        drop(tx);
        let frame = next_frame(&mut body).await.unwrap().unwrap();
        assert!(frame.is_data());
        assert!(body.is_end_stream());
    }

    /// Cancels the request as it ends, so the cancellation lands in the same
    /// `poll_frame` that produced the message, after its check has passed.
    struct CancellingSource {
        message: Option<Bytes>,
        cancel: Option<CancellationToken>,
    }

    impl Stream for CancellingSource {
        type Item = Result<Bytes, Status>;

        fn poll_next(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Option<Self::Item>> {
            if let Some(message) = self.message.take() {
                return Poll::Ready(Some(Ok(message)));
            }
            if let Some(token) = self.cancel.take() {
                token.cancel();
            }
            Poll::Ready(None)
        }
    }

    #[test]
    fn cancelled_as_source_ends_does_not_end_the_stream() {
        let token = CancellationToken::new();
        let mut body = pin!(EncodeBody::new_client_with_cancellation(
            BytesEncoder,
            CancellingSource {
                message: Some(Bytes::from_static(b"hi")),
                cancel: Some(token.clone()),
            },
            None,
            None,
            Some(token),
        ));
        let cx = &mut Context::from_waker(std::task::Waker::noop());

        let Poll::Ready(Some(Ok(frame))) = body.as_mut().poll_frame(cx) else {
            panic!("expected a data frame");
        };
        assert!(frame.is_data());
        assert!(
            !body.is_end_stream(),
            "a cancelled request must not end gracefully"
        );

        let Poll::Ready(Some(Err(status))) = body.as_mut().poll_frame(cx) else {
            panic!("expected the body to fail");
        };
        assert_eq!(status.code(), crate::Code::Cancelled);
    }
}
