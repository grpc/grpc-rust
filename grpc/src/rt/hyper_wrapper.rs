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

use std::future::Future;
use std::io;
use std::pin::Pin;
use std::task::Context;
use std::task::Poll;
use std::time::Instant;

use hyper::rt::Executor;
use hyper::rt::Timer;
use pin_project_lite::pin_project;
use tokio::sync::oneshot;

use crate::private;
use crate::rt::GrpcEndpoint;
use crate::rt::GrpcRuntime;

/// Adapts a runtime to a hyper compatible executor.
#[derive(Clone)]
pub(crate) struct HyperCompatExec {
    pub(crate) inner: GrpcRuntime,
}

impl<F> Executor<F> for HyperCompatExec
where
    F: Future + Send + 'static,
    F::Output: Send + 'static,
{
    fn execute(&self, fut: F) {
        self.inner.spawn(Box::pin(async {
            let _ = fut.await;
        }));
    }
}

struct HyperCompatSleep {
    inner: Pin<Box<dyn super::Sleep>>,
}

impl Future for HyperCompatSleep {
    type Output = ();

    fn poll(
        mut self: Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Self::Output> {
        self.inner.as_mut().poll(cx)
    }
}

impl hyper::rt::Sleep for HyperCompatSleep {}

/// Adapts a runtime to a hyper compatible timer.
pub(crate) struct HyperCompatTimer {
    pub(crate) inner: GrpcRuntime,
}

impl Timer for HyperCompatTimer {
    fn sleep(&self, duration: std::time::Duration) -> Pin<Box<dyn hyper::rt::Sleep>> {
        let sleep = self.inner.sleep(duration);
        Box::pin(HyperCompatSleep { inner: sleep })
    }

    fn sleep_until(&self, deadline: Instant) -> Pin<Box<dyn hyper::rt::Sleep>> {
        let now = self.inner.now();
        let duration = deadline.saturating_duration_since(now);
        self.sleep(duration)
    }

    fn now(&self) -> Instant {
        self.inner.now()
    }
}

// The following adapters are copied from hyper:
// https://github.com/hyperium/hyper/blob/v1.6.0/benches/support/tokiort.rs

pin_project! {
    /// A wrapper to make any `GrpcEndpoint` compatible with Hyper. It implements
    /// Tokio's async IO traits.
    pub(crate) struct HyperStream {
        #[pin]
        inner: Box<dyn GrpcEndpoint>,
        // Present until the peer's initial SETTINGS frame has been read, if
        // requested.
        initial_settings: Option<InitialSettingsDetector>,
    }
}

impl HyperStream {
    /// Creates a new `HyperStream` from a type implementing `TcpStream`.
    pub fn new(stream: Box<dyn GrpcEndpoint>) -> Self {
        Self {
            inner: stream,
            initial_settings: None,
        }
    }

    /// Creates a new `HyperStream` for the client side of an HTTP/2 connection,
    /// and a receiver for the outcome of reading the server's initial SETTINGS
    /// frame, which hyper does not report.
    ///
    /// The receiver gets `Ok` once the whole frame has been read, or an error if
    /// the server sent anything else first, a read fails, or the server closes
    /// the connection.  It is closed without a value if the returned
    /// `HyperStream` is dropped before any of these happen, e.g. because the
    /// connection attempt was cancelled.
    pub fn with_initial_settings(
        stream: Box<dyn GrpcEndpoint>,
    ) -> (Self, oneshot::Receiver<Result<(), String>>) {
        let (tx, rx) = oneshot::channel();
        let stream = Self {
            inner: stream,
            initial_settings: Some(InitialSettingsDetector {
                header: [0; FRAME_HEADER_LEN],
                bytes_read: 0,
                tx,
            }),
        };
        (stream, rx)
    }
}

/// The length of an HTTP/2 frame header (RFC 9113, section 4.1).
const FRAME_HEADER_LEN: usize = 9;

/// Finds the end of the SETTINGS frame that must be the first frame sent by an
/// HTTP/2 server (RFC 9113, section 3.4).
///
/// TODO: H2 and hyper have open upstream PRs to add this functionality there;
/// swap to it when it's available.
struct InitialSettingsDetector {
    header: [u8; FRAME_HEADER_LEN],
    /// The number of bytes read so far, including the header.
    bytes_read: usize,
    tx: oneshot::Sender<Result<(), String>>,
}

impl InitialSettingsDetector {
    /// Processes the next bytes read from the server, where empty `data` means
    /// the server closed the connection.  Reports the outcome if it is known;
    /// otherwise returns the detector to process later reads.
    fn read(mut self, data: &[u8]) -> Option<Self> {
        const SETTINGS: u8 = 0x4;
        const ACK: u8 = 0x1;

        if data.is_empty() {
            self.fail("connection closed before receiving the server's HTTP/2 SETTINGS");
            return None;
        }
        if self.bytes_read < FRAME_HEADER_LEN {
            let n = data.len().min(FRAME_HEADER_LEN - self.bytes_read);
            self.header[self.bytes_read..][..n].copy_from_slice(&data[..n]);
        }
        self.bytes_read += data.len();
        if self.bytes_read < FRAME_HEADER_LEN {
            return Some(self);
        }

        let [len0, len1, len2, frame_type, flags, ..] = self.header;
        if frame_type != SETTINGS || flags & ACK != 0 {
            self.fail("the server did not start the HTTP/2 connection with a SETTINGS frame");
            return None;
        }
        let payload_len = u32::from_be_bytes([0, len0, len1, len2]) as usize;
        if self.bytes_read < FRAME_HEADER_LEN + payload_len {
            return Some(self);
        }
        let _ = self.tx.send(Ok(()));
        None
    }

    /// Reports that a read failed before the SETTINGS frame was received.
    fn read_failed(self, err: &io::Error) {
        self.fail(format!(
            "connection failed before receiving the server's HTTP/2 SETTINGS: {err}"
        ));
    }

    fn fail(self, err: impl Into<String>) {
        let _ = self.tx.send(Err(err.into()));
    }
}

impl hyper::rt::Read for HyperStream {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        mut buf: hyper::rt::ReadBufCursor<'_>,
    ) -> Poll<Result<(), io::Error>> {
        let this = self.project();
        let n = unsafe {
            let mut tbuf = tokio::io::ReadBuf::uninit(buf.as_mut());
            match this
                .inner
                .poll_read_private(cx, &mut tbuf, private::SealedToken)
            {
                Poll::Ready(Ok(())) => {
                    // A read into a full buffer returns nothing, but that
                    // doesn't mean EOF, so the detector shouldn't be updated.
                    if tbuf.capacity() > 0
                        && let Some(detector) = this.initial_settings.take()
                    {
                        *this.initial_settings = detector.read(tbuf.filled());
                    }
                    tbuf.filled().len()
                }
                Poll::Ready(Err(err)) => {
                    if let Some(detector) = this.initial_settings.take() {
                        detector.read_failed(&err);
                    }
                    return Poll::Ready(Err(err));
                }
                Poll::Pending => return Poll::Pending,
            }
        };

        unsafe {
            buf.advance(n);
        }
        Poll::Ready(Ok(()))
    }
}

impl hyper::rt::Write for HyperStream {
    fn poll_write(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<Result<usize, io::Error>> {
        self.project()
            .inner
            .poll_write_private(cx, buf, private::SealedToken)
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Result<(), io::Error>> {
        self.project()
            .inner
            .poll_flush_private(cx, private::SealedToken)
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Result<(), io::Error>> {
        self.project()
            .inner
            .poll_shutdown_private(cx, private::SealedToken)
    }

    fn is_write_vectored(&self) -> bool {
        self.inner.is_write_vectored_private(private::SealedToken)
    }

    fn poll_write_vectored(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        bufs: &[io::IoSlice<'_>],
    ) -> Poll<Result<usize, io::Error>> {
        self.project()
            .inner
            .poll_write_vectored_private(cx, bufs, private::SealedToken)
    }
}
