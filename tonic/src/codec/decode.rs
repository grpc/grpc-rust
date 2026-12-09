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

use super::compression::{CompressionEncoding, CompressionSettings, decompress};
use super::{BufferSettings, DEFAULT_MAX_RECV_MESSAGE_SIZE, DecodeBuf, Decoder, HEADER_SIZE};
use crate::{Code, Status, body::Body, metadata::MetadataMap};
use bytes::{Buf, BufMut, Bytes, BytesMut};
use http::{HeaderMap, StatusCode};
use http_body::Body as HttpBody;
use http_body_util::BodyExt;
use std::{
    fmt, future,
    num::NonZeroUsize,
    pin::Pin,
    task::ready,
    task::{Context, Poll},
};
use sync_wrapper::SyncWrapper;
use tokio_stream::Stream;
use tracing::{debug, trace};

/// Streaming requests and responses.
///
/// This will wrap some inner [`Body`] and [`Decoder`] and provide an interface
/// to fetch the message stream and trailing metadata
pub struct Streaming<T> {
    decoder: SyncWrapper<Box<dyn Decoder<Item = T, Error = Status> + Send + 'static>>,
    inner: StreamingInner,
}

struct StreamingInner {
    body: SyncWrapper<Body>,
    state: State,
    direction: Direction,
    header: BytesMut,
    buf: BytesMut,
    pending: Bytes,
    trailers: Option<HeaderMap>,
    decompress_buf: BytesMut,
    encoding: Option<CompressionEncoding>,
    max_message_size: Option<usize>,
    message_alignment: Option<NonZeroUsize>,
}

impl<T> Unpin for Streaming<T> {}

#[derive(Debug, Clone)]
enum State {
    ReadHeader,
    ReadBody {
        compression: Option<CompressionEncoding>,
        len: usize,
    },
    Error(Option<Status>),
}

#[derive(Debug, PartialEq, Eq)]
enum Direction {
    Request,
    Response(StatusCode),
    EmptyResponse,
}

impl<T> Streaming<T> {
    /// Create a new streaming response in the grpc response format for decoding a response [Body]
    /// into message of type T
    pub fn new_response<B, D>(
        decoder: D,
        body: B,
        status_code: StatusCode,
        encoding: Option<CompressionEncoding>,
        max_message_size: Option<usize>,
    ) -> Self
    where
        B: HttpBody + Send + 'static,
        B::Error: Into<crate::BoxError>,
        D: Decoder<Item = T, Error = Status> + Send + 'static,
    {
        Self::new(
            decoder,
            body,
            Direction::Response(status_code),
            encoding,
            max_message_size,
            None,
        )
    }

    pub(crate) fn new_response_with_alignment<B, D>(
        decoder: D,
        body: B,
        status_code: StatusCode,
        encoding: Option<CompressionEncoding>,
        max_message_size: Option<usize>,
        message_alignment: Option<NonZeroUsize>,
    ) -> Self
    where
        B: HttpBody + Send + 'static,
        B::Error: Into<crate::BoxError>,
        D: Decoder<Item = T, Error = Status> + Send + 'static,
    {
        Self::new(
            decoder,
            body,
            Direction::Response(status_code),
            encoding,
            max_message_size,
            message_alignment,
        )
    }

    /// Create empty response. For creating responses that have no content (headers + trailers only)
    pub fn new_empty<B, D>(decoder: D, body: B) -> Self
    where
        B: HttpBody + Send + 'static,
        B::Error: Into<crate::BoxError>,
        D: Decoder<Item = T, Error = Status> + Send + 'static,
    {
        Self::new(decoder, body, Direction::EmptyResponse, None, None, None)
    }

    /// Create a new streaming request in the grpc response format for decoding a request [Body]
    /// into message of type T
    pub fn new_request<B, D>(
        decoder: D,
        body: B,
        encoding: Option<CompressionEncoding>,
        max_message_size: Option<usize>,
    ) -> Self
    where
        B: HttpBody + Send + 'static,
        B::Error: Into<crate::BoxError>,
        D: Decoder<Item = T, Error = Status> + Send + 'static,
    {
        Self::new(
            decoder,
            body,
            Direction::Request,
            encoding,
            max_message_size,
            None,
        )
    }

    fn new<B, D>(
        decoder: D,
        body: B,
        direction: Direction,
        encoding: Option<CompressionEncoding>,
        max_message_size: Option<usize>,
        message_alignment: Option<NonZeroUsize>,
    ) -> Self
    where
        B: HttpBody + Send + 'static,
        B::Error: Into<crate::BoxError>,
        D: Decoder<Item = T, Error = Status> + Send + 'static,
    {
        let buffer_settings = decoder.buffer_settings();
        let buffer_size = buffer_settings.buffer_size;
        let (header, buf) = if message_alignment.is_some() {
            (BytesMut::with_capacity(HEADER_SIZE), BytesMut::new())
        } else {
            (BytesMut::new(), BytesMut::with_capacity(buffer_size))
        };
        Self {
            decoder: SyncWrapper::new(Box::new(decoder)),
            inner: StreamingInner {
                body: SyncWrapper::new(Body::new(
                    body.map_frame(|frame| {
                        frame.map_data(|mut buf| buf.copy_to_bytes(buf.remaining()))
                    })
                    .map_err(|err| Status::map_error(err.into())),
                )),
                state: State::ReadHeader,
                direction,
                header,
                buf,
                pending: Bytes::new(),
                trailers: None,
                decompress_buf: BytesMut::new(),
                encoding,
                max_message_size,
                message_alignment,
            },
        }
    }
}

impl StreamingInner {
    fn decode_chunk(
        &mut self,
        buffer_settings: BufferSettings,
    ) -> Result<Option<DecodeBuf<'_>>, Status> {
        if let State::ReadHeader = self.state {
            let (compression_flag, len) = if self.message_alignment.is_some() {
                let Ok(header) = <&[u8; HEADER_SIZE]>::try_from(self.header.as_ref()) else {
                    return Ok(None);
                };
                (
                    header[0],
                    u32::from_be_bytes(header[1..].try_into().unwrap()) as usize,
                )
            } else {
                if self.buf.remaining() < HEADER_SIZE {
                    return Ok(None);
                }
                (self.buf.get_u8(), self.buf.get_u32() as usize)
            };

            let compression_encoding = match compression_flag {
                0 => None,
                1 => {
                    {
                        if self.encoding.is_some() {
                            self.encoding
                        } else {
                            // https://grpc.github.io/grpc/core/md_doc_compression.html
                            // An ill-constructed message with its Compressed-Flag bit set but lacking a grpc-encoding
                            // entry different from identity in its metadata MUST fail with INTERNAL status,
                            // its associated description indicating the invalid Compressed-Flag condition.
                            return Err(Status::internal(
                                "protocol error: received message with compressed-flag but no grpc-encoding was specified",
                            ));
                        }
                    }
                }
                f => {
                    trace!("unexpected compression flag");
                    let message = if let Direction::Response(status) = self.direction {
                        format!(
                            "protocol error: received message with invalid compression flag: {f} (valid flags are 0 and 1) while receiving response with status: {status}"
                        )
                    } else {
                        format!(
                            "protocol error: received message with invalid compression flag: {f} (valid flags are 0 and 1), while sending request"
                        )
                    };
                    return Err(Status::internal(message));
                }
            };

            let limit = self
                .max_message_size
                .unwrap_or(DEFAULT_MAX_RECV_MESSAGE_SIZE);
            if len > limit {
                return Err(Status::out_of_range(format!(
                    "Error, decoded message length too large: found {len} bytes, the limit is: {limit} bytes"
                )));
            }

            if let Some(alignment) = self.message_alignment {
                self.header.clear();
                self.buf = aligned_bytes_mut(len, alignment, 0);
            } else {
                self.buf.reserve(len);
            }

            self.state = State::ReadBody {
                compression: compression_encoding,
                len,
            }
        }

        if let State::ReadBody { len, compression } = self.state {
            // if we haven't read enough of the message then return and keep
            // reading
            if self.buf.remaining() < len || self.buf.len() < len {
                return Ok(None);
            }

            let decode_buf = if let Some(encoding) = compression {
                self.decompress_buf.clear();
                let limit = self
                    .max_message_size
                    .unwrap_or(DEFAULT_MAX_RECV_MESSAGE_SIZE);
                let limited_out_buf = (&mut self.decompress_buf).limit(limit);

                if let Err(err) = decompress(
                    CompressionSettings {
                        encoding,
                        buffer_growth_interval: buffer_settings.buffer_size,
                    },
                    &mut self.buf,
                    limited_out_buf,
                    len,
                ) {
                    if matches!(err.kind(), std::io::ErrorKind::WriteZero) {
                        return Err(Status::resource_exhausted(format!(
                            "Error decompressing: size limit, of {limit} bytes, exceeded while decompressing message"
                        )));
                    }
                    let message = if let Direction::Response(status) = self.direction {
                        format!(
                            "Error decompressing: {err}, while receiving response with status: {status}"
                        )
                    } else {
                        format!("Error decompressing: {err}, while sending request")
                    };
                    return Err(Status::internal(message));
                }
                let decompressed_len = self.decompress_buf.len();
                DecodeBuf::new(&mut self.decompress_buf, decompressed_len)
            } else {
                DecodeBuf::new(&mut self.buf, len)
            };

            return Ok(Some(decode_buf));
        }

        Ok(None)
    }

    // Returns Some(()) if data was found or None if the loop in `poll_next` should break
    fn poll_frame(&mut self, cx: &mut Context<'_>) -> Poll<Result<Option<()>, Status>> {
        if self.message_alignment.is_some() && self.append_pending() {
            return Poll::Ready(Ok(Some(())));
        }

        let frame = match ready!(Pin::new(self.body.get_mut()).poll_frame(cx)) {
            Some(Ok(frame)) => frame,
            Some(Err(status)) => {
                if self.direction == Direction::Request && status.code() == Code::Cancelled {
                    return Poll::Ready(Ok(None));
                }

                let _ = std::mem::replace(&mut self.state, State::Error(Some(status.clone())));
                debug!("decoder inner stream error: {:?}", status);
                return Poll::Ready(Err(status));
            }
            None => {
                // FIXME: improve buf usage.
                return Poll::Ready(self.end_of_stream().map(|()| None));
            }
        };

        Poll::Ready(if frame.is_data() {
            let data = frame.into_data().unwrap();
            if self.message_alignment.is_some() {
                debug_assert!(self.pending.is_empty());
                self.pending = data;
                self.append_pending();
            } else {
                self.buf.put(data);
            }
            Ok(Some(()))
        } else if frame.is_trailers() {
            if let Some(trailers) = &mut self.trailers {
                trailers.extend(frame.into_trailers().unwrap());
            } else {
                self.trailers = Some(frame.into_trailers().unwrap());
            }

            self.end_of_stream().map(|()| None)
        } else {
            panic!("unexpected frame: {frame:?}");
        })
    }

    fn append_pending(&mut self) -> bool {
        let remaining = match self.state {
            State::ReadHeader => HEADER_SIZE.saturating_sub(self.header.len()),
            State::ReadBody { len, .. } => len.saturating_sub(self.buf.len()),
            State::Error(_) => 0,
        };
        let to_append = remaining.min(self.pending.len());
        if to_append == 0 {
            return false;
        }
        match self.state {
            State::ReadHeader => self.header.put(self.pending.split_to(to_append)),
            State::ReadBody { .. } => self.buf.put(self.pending.split_to(to_append)),
            State::Error(_) => unreachable!(),
        }
        true
    }

    /// Ends the message stream. A body that stops partway through a message
    /// fails with `INTERNAL`, whatever status the trailers carry, as required
    /// by "End of stream" in the gRPC over HTTP/2 spec. The error is yielded
    /// once.
    fn end_of_stream(&mut self) -> Result<(), Status> {
        if matches!(self.state, State::ReadHeader) && !self.buf.has_remaining() {
            return Ok(());
        }
        trace!("unexpected EOF decoding stream, state: {:?}", self.state);
        self.state = State::Error(None);
        Err(Status::internal("Unexpected EOF decoding stream."))
    }

    fn response(&mut self) -> Result<(), Status> {
        if let Direction::Response(status) = self.direction
            && let Err(Some(e)) = crate::status::infer_grpc_status(self.trailers.as_ref(), status)
        {
            // If the trailers contain a grpc-status, then we should return that as the error
            // and otherwise stop the stream (by taking the error state)
            self.trailers.take();
            return Err(e);
        }
        Ok(())
    }
}

fn aligned_bytes_mut(capacity: usize, alignment: NonZeroUsize, aligned_offset: usize) -> BytesMut {
    let alignment = alignment.get();
    let mut buf = BytesMut::with_capacity(
        capacity
            .checked_add(alignment - 1)
            .expect("aligned decode buffer capacity overflow"),
    );
    let padding = (alignment - ((buf.as_ptr() as usize + aligned_offset) % alignment)) % alignment;
    buf.resize(padding, 0);
    let aligned = buf.split_off(padding);
    debug_assert_eq!((aligned.as_ptr() as usize + aligned_offset) % alignment, 0);
    aligned
}

impl<T> Streaming<T> {
    /// Fetch the next message from this stream.
    ///
    /// # Return value
    ///
    /// - `Result::Err(val)` means a gRPC error was sent by the sender instead
    ///   of a valid response message. Refer to [`Status::code`] and
    ///   [`Status::message`] to examine possible error causes.
    ///
    /// - `Result::Ok(None)` means the stream was closed by the sender and no
    ///   more messages will be delivered. Further attempts to call
    ///   [`Streaming::message`] will result in the same return value.
    ///
    /// - `Result::Ok(Some(val))` means the sender streamed a valid response
    ///   message `val`.
    ///
    /// ```rust
    /// # use tonic::{Streaming, Status, codec::Decoder};
    /// # use std::fmt::Debug;
    /// # async fn next_message_ex<T, D>(mut request: Streaming<T>) -> Result<(), Status>
    /// # where T: Debug,
    /// # D: Decoder<Item = T, Error = Status> + Send  + 'static,
    /// # {
    /// if let Some(next_message) = request.message().await? {
    ///     println!("{:?}", next_message);
    /// }
    /// # Ok(())
    /// # }
    /// ```
    pub async fn message(&mut self) -> Result<Option<T>, Status> {
        match future::poll_fn(|cx| Pin::new(&mut *self).poll_next(cx)).await {
            Some(Ok(m)) => Ok(Some(m)),
            Some(Err(e)) => Err(e),
            None => Ok(None),
        }
    }

    /// Fetch the trailing metadata.
    ///
    /// This will drain the stream of all its messages to receive the trailing
    /// metadata. If [`Streaming::message`] returns `None` then this function
    /// will not need to poll for trailers since the body was totally consumed.
    ///
    /// ```rust
    /// # use tonic::{Streaming, Status};
    /// # async fn trailers_ex<T>(mut request: Streaming<T>) -> Result<(), Status> {
    /// if let Some(metadata) = request.trailers().await? {
    ///     println!("{:?}", metadata);
    /// }
    /// # Ok(())
    /// # }
    /// ```
    pub async fn trailers(&mut self) -> Result<Option<MetadataMap>, Status> {
        // Shortcut to see if we already pulled the trailers in the stream step
        // we need to do that so that the stream can error on trailing grpc-status
        if let Some(trailers) = self.inner.trailers.take() {
            return Ok(Some(MetadataMap::from_headers(trailers)));
        }

        // To fetch the trailers we must clear the body and drop it.
        while self.message().await?.is_some() {}

        // Since we call poll_trailers internally on poll_next we need to
        // check if it got cached again.
        if let Some(trailers) = self.inner.trailers.take() {
            return Ok(Some(MetadataMap::from_headers(trailers)));
        }

        // We've polled through all the frames, and still no trailers, return None
        Ok(None)
    }

    fn decode_chunk(&mut self) -> Result<Option<T>, Status> {
        match self
            .inner
            .decode_chunk(self.decoder.get_mut().buffer_settings())?
        {
            Some(mut decode_buf) => match self.decoder.get_mut().decode(&mut decode_buf)? {
                Some(msg) => {
                    self.inner.state = State::ReadHeader;
                    if self.inner.message_alignment.is_some() {
                        self.inner.buf = BytesMut::new();
                    }
                    Ok(Some(msg))
                }
                None => Ok(None),
            },
            None => Ok(None),
        }
    }
}

impl<T> Stream for Streaming<T> {
    type Item = Result<T, Status>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        loop {
            // When the stream encounters an error yield that error once and then on subsequent
            // calls to poll_next return Poll::Ready(None) indicating that the stream has been
            // fully exhausted.
            if let State::Error(status) = &mut self.inner.state {
                return Poll::Ready(status.take().map(Err));
            }

            if let Some(item) = self.decode_chunk()? {
                return Poll::Ready(Some(Ok(item)));
            }

            if ready!(self.inner.poll_frame(cx))?.is_none() {
                match self.inner.response() {
                    Ok(()) => return Poll::Ready(None),
                    Err(err) => self.inner.state = State::Error(Some(err)),
                }
            }
        }
    }
}

impl<T> fmt::Debug for Streaming<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Streaming").finish()
    }
}

#[cfg(test)]
static_assertions::assert_impl_all!(Streaming<()>: Send, Sync);

#[cfg(test)]
mod tests {
    use super::*;
    use bytes::Bytes;
    use http::HeaderValue;
    use http_body::Frame;
    use http_body_util::StreamBody;

    const MESSAGE: &[u8] = b"message";

    #[tokio::test]
    async fn aligns_uncompressed_response_messages() {
        struct AddressDecoder;

        impl Decoder for AddressDecoder {
            type Item = (usize, Bytes);
            type Error = Status;

            fn decode(&mut self, buf: &mut DecodeBuf<'_>) -> Result<Option<Self::Item>, Status> {
                let address = buf.chunk().as_ptr() as usize;
                let message = buf.copy_to_bytes(buf.remaining());
                Ok(Some((address, message)))
            }
        }

        let messages = [Bytes::from(vec![1; 257]), Bytes::from(vec![2; 4097])];
        let mut encoded = BytesMut::new();
        for message in &messages {
            encoded.put_u8(0);
            encoded.put_u32(message.len() as u32);
            encoded.put_slice(message);
        }
        let encoded = encoded.freeze();
        for frame_size in [37, encoded.len()] {
            let encoded = encoded.clone();
            let frames = std::iter::once(Ok(Frame::data(Bytes::new())))
                .chain((0..encoded.len()).step_by(frame_size).map(move |start| {
                    let end = (start + frame_size).min(encoded.len());
                    Ok::<_, Status>(Frame::data(encoded.slice(start..end)))
                }))
                .chain(std::iter::once(Ok(Frame::trailers(status_trailers("0")))));
            let body = StreamBody::new(tokio_stream::iter(frames));
            let mut stream = Streaming::new_response_with_alignment(
                AddressDecoder,
                body,
                StatusCode::OK,
                None,
                None,
                NonZeroUsize::new(64),
            );

            for expected in &messages {
                let (address, actual) = stream.message().await.unwrap().unwrap();
                assert_eq!(address % 64, 0);
                assert_eq!(&actual, expected);
            }
            assert!(stream.message().await.unwrap().is_none());
        }
    }

    // Bytes that stop partway through the message after `MESSAGE`.
    const TRUNCATED_TAILS: [&[u8]; 3] = [
        // Part of a message header.
        &[0, 0, 0],
        // A header announcing 5 bytes, with none of them.
        &[0, 0, 0, 0, 5],
        // A header announcing 5 bytes, with 2 of them.
        &[0, 0, 0, 0, 5, 1, 2],
    ];

    #[tokio::test]
    async fn request_ending_partway_through_message_is_internal() {
        for tail in TRUNCATED_TAILS {
            for trailers in [None, Some(HeaderMap::new())] {
                let case = format!("tail {tail:?}, trailers {trailers:?}");
                let stream = Streaming::new_request(BytesDecoder, body(tail, trailers), None, None);
                assert_truncated(stream, &case).await;
            }
        }
    }

    #[tokio::test]
    async fn response_ending_partway_through_message_is_internal() {
        for tail in TRUNCATED_TAILS {
            // The truncation is reported whether the trailers are missing or
            // carry an OK or non-OK status.
            for grpc_status in [None, Some("0"), Some("14")] {
                let case = format!("tail {tail:?}, grpc-status {grpc_status:?}");
                let stream = Streaming::new_response(
                    BytesDecoder,
                    body(tail, grpc_status.map(status_trailers)),
                    StatusCode::OK,
                    None,
                    None,
                );
                assert_truncated(stream, &case).await;
            }
        }
    }

    #[tokio::test]
    async fn stream_ending_on_message_boundary_is_not_truncated() {
        // A request body that ends after a complete message ends the stream.
        let mut request = Streaming::new_request(BytesDecoder, body(&[], None), None, None);
        assert_message(&mut request).await;
        assert!(request.message().await.unwrap().is_none());

        // A zero-length message at the end is complete, not truncated.
        let mut empty_last =
            Streaming::new_request(BytesDecoder, body(&[0, 0, 0, 0, 0], None), None, None);
        assert_message(&mut empty_last).await;
        let message = empty_last.message().await.unwrap();
        assert_eq!(message.as_deref(), Some(&b""[..]));
        assert!(empty_last.message().await.unwrap().is_none());

        // OK trailers after a complete message end the stream.
        let mut ok = Streaming::new_response(
            BytesDecoder,
            body(&[], Some(status_trailers("0"))),
            StatusCode::OK,
            None,
            None,
        );
        assert_message(&mut ok).await;
        assert!(ok.message().await.unwrap().is_none());

        // A non-OK status in the trailers is reported as sent.
        let mut unavailable = Streaming::new_response(
            BytesDecoder,
            body(&[], Some(status_trailers("14"))),
            StatusCode::OK,
            None,
            None,
        );
        assert_message(&mut unavailable).await;
        let err = unavailable.message().await.unwrap_err();
        assert_eq!(err.code(), Code::Unavailable, "{err:?}");
    }

    struct BytesDecoder;

    impl Decoder for BytesDecoder {
        type Item = Bytes;
        type Error = Status;

        fn decode(&mut self, buf: &mut DecodeBuf<'_>) -> Result<Option<Bytes>, Status> {
            Ok(Some(buf.copy_to_bytes(buf.remaining())))
        }
    }

    // A body holding `MESSAGE`, then `tail`, then `trailers` if present.
    fn body(
        tail: &[u8],
        trailers: Option<HeaderMap>,
    ) -> StreamBody<impl Stream<Item = Result<Frame<Bytes>, Status>>> {
        let mut data = BytesMut::new();
        data.put_u8(0);
        data.put_u32(MESSAGE.len() as u32);
        data.put_slice(MESSAGE);
        data.put_slice(tail);
        let frames =
            std::iter::once(Frame::data(data.freeze())).chain(trailers.map(Frame::trailers));
        StreamBody::new(tokio_stream::iter(frames.map(Ok)))
    }

    fn status_trailers(grpc_status: &'static str) -> HeaderMap {
        let mut trailers = HeaderMap::new();
        trailers.insert(Status::GRPC_STATUS, HeaderValue::from_static(grpc_status));
        trailers
    }

    async fn assert_message(stream: &mut Streaming<Bytes>) {
        let message = stream.message().await.unwrap();
        assert_eq!(message.as_deref(), Some(MESSAGE));
    }

    async fn assert_truncated(mut stream: Streaming<Bytes>, case: &str) {
        // The complete message before the truncation is still delivered.
        let message = stream.message().await.unwrap();
        assert_eq!(message.as_deref(), Some(MESSAGE), "{case}");

        // The truncation fails the stream with INTERNAL.
        let err = stream.message().await.unwrap_err();
        assert_eq!(err.code(), Code::Internal, "{case}: {err:?}");

        // The error is yielded once, then the stream ends.
        let after = stream.message().await;
        assert!(matches!(after, Ok(None)), "{case}: {after:?}");
    }
}
