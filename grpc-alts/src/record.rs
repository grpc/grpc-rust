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

//! The ALTS record protocol: framing and protection of application data after
//! the handshake has completed.
//!
//! Each frame has the following layout:
//!
//! ```text
//! +----------------+----------------+-----------------------+
//! | length (4, LE) | type (4, LE)   | protected payload     |
//! +----------------+----------------+-----------------------+
//! ```
//!
//! `length` covers everything after the length field itself and `type` is
//! always 6.
//!
//! # Memory management
//!
//! Idle connections keep memory usage low so large numbers of parked
//! connections do not pin large per-connection buffers:
//!
//! - On the read path, `read_buf` retains at most `INITIAL_READ_CAPACITY` when
//!   idle. Ideally it would be dropped completely on `Poll::Pending`, but `h2`
//!   polls the reader on any connection wakeup (including writes), which would
//!   repeatedly allocate and free `INITIAL_READ_CAPACITY`. If `read_buf` grew
//!   beyond `INITIAL_READ_CAPACITY` (for a large frame), it is released on
//!   `Poll::Pending` once no partial frame is buffered; it is always released
//!   on EOF or error. For security, `read_buf` grows geometrically with bytes
//!   actually received rather than allocating the peer-declared frame length up
//!   front, preventing a peer from forcing a 1 MiB allocation with just a
//!   4-byte header.
//! - On the write path, frames up to `STACK_WRITE_BUF_SIZE` (all outgoing
//!   frames in production while `MAX_FRAME_SIZE == STACK_WRITE_BUF_SIZE`) are
//!   encrypted into a stack buffer and written directly to `inner`; `write_buf`
//!   is only allocated for any unwritten remainder (or larger frames in tests)
//!   and is released once drained.

use std::io;
use std::io::IoSlice;
use std::mem::MaybeUninit;
use std::ops::Range;
use std::pin::Pin;
use std::task::Context;
use std::task::Poll;
use std::task::ready;

use tokio::io::AsyncRead;
use tokio::io::AsyncWrite;
use tokio::io::ReadBuf;

use crate::crypt::CryptError;
use crate::crypt::Crypter;
use crate::crypt::Direction;
use crate::crypt::KEY_LEN;

const LENGTH_FIELD_LEN: usize = 4;
const TYPE_FIELD_LEN: usize = 4;
const HEADER_LEN: usize = LENGTH_FIELD_LEN + TYPE_FIELD_LEN;
const FRAME_TYPE: u32 = 6;

/// The largest frame accepted from the peer, excluding the 4-byte length field.
const MAX_ALLOWED_FRAME_SIZE: usize = 1024 * 1024;
/// The smallest frame size that may be negotiated, and the frame size used
/// when the peer does not advertise one.
const MIN_FRAME_SIZE: usize = 16 * 1024;
/// The largest frame size this implementation advertises to the peer.
///
/// Kept at 16 KiB rather than C++/Java's 128 KiB because `aws-lc-rs`'s
/// one-shot AEAD API and tokio's byte-stream `AsyncRead`/`AsyncWrite` traits
/// require a contiguous buffer per frame rather than scatter/gather I/O, so
/// larger frames increase per-frame memory usage. Frame size negotiation is
/// still performed so this cap can easily be tuned later.
pub const MAX_FRAME_SIZE: usize = 16 * 1024;

/// Stack buffer size for encrypting outgoing frames without heap allocation.
const STACK_WRITE_BUF_SIZE: usize = MAX_FRAME_SIZE;
/// Initial capacity allocated for `read_buf` when reading from `inner`.
/// Includes `+ LENGTH_FIELD_LEN` because gRPC C++ excludes the 4-byte length
/// field from its negotiated `max_frame_size`, sending up to 16 KiB + 4.
const INITIAL_READ_CAPACITY: usize = MAX_FRAME_SIZE + LENGTH_FIELD_LEN;
/// Minimum spare capacity ensured in `read_buf` before calling `inner.poll_read`
/// (capped at the remaining bytes of the current frame, so this mainly governs
/// growth for frames larger than `INITIAL_READ_CAPACITY`).
const MIN_READ_SIZE: usize = 8 * 1024;

/// Determines the size of the frames to send given the peer's advertised
/// maximum (`0` if the peer did not advertise one).
pub fn negotiated_frame_size(peer_max_frame_size: u32) -> usize {
    if peer_max_frame_size == 0 {
        // Frame size negotiation is not performed if the peer does not send a
        // max frame size (e.g. older peers).
        return MIN_FRAME_SIZE;
    }
    (peer_max_frame_size as usize).clamp(MIN_FRAME_SIZE, MAX_FRAME_SIZE)
}

fn crypt_err(e: CryptError) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, e)
}

fn invalid_data(msg: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, msg)
}

/// Parses and validates an ALTS frame header from `bytes`, returning the total
/// wire size of the frame (including the 4-byte length field) once the full
/// 8-byte header is present.
fn parse_header(bytes: &[u8]) -> io::Result<Option<usize>> {
    if bytes.len() < LENGTH_FIELD_LEN {
        return Ok(None);
    }
    let len = u32::from_le_bytes(bytes[..LENGTH_FIELD_LEN].try_into().unwrap()) as usize;
    if len < TYPE_FIELD_LEN {
        return Err(invalid_data("ALTS frame too small"));
    }
    if len > MAX_ALLOWED_FRAME_SIZE {
        return Err(invalid_data("ALTS frame too large"));
    }
    if bytes.len() < HEADER_LEN {
        return Ok(None);
    }
    let frame_type = u32::from_le_bytes(bytes[LENGTH_FIELD_LEN..HEADER_LEN].try_into().unwrap());
    if frame_type != FRAME_TYPE {
        return Err(invalid_data("invalid ALTS frame type"));
    }
    Ok(Some(LENGTH_FIELD_LEN + len))
}

fn copy_slices(bufs: &[IoSlice<'_>], mut needed: usize, mut push: impl FnMut(&[u8])) {
    for slice in bufs {
        if needed == 0 {
            break;
        }
        let n = needed.min(slice.len());
        push(&slice[..n]);
        needed -= n;
    }
}

/// An [`AsyncRead`] + [`AsyncWrite`] stream that protects data written to and
/// read from `T` using the ALTS record protocol.
pub struct AltsRecordStream<T> {
    inner: T,

    encrypter: Crypter,
    /// The maximum number of plaintext bytes in a single sent frame.
    max_plaintext_per_frame: usize,
    /// Protected frames that have not yet been written to `inner`.
    write_buf: Vec<u8>,
    /// The number of bytes at the start of `write_buf` already written.
    write_pos: usize,
    write_failed: bool,

    decrypter: Crypter,
    /// Bytes read from `inner`:
    /// - `plaintext`: decrypted bytes not yet returned to the reader
    /// - `read_pos..read_buf.len()`: encrypted bytes not yet decrypted
    read_buf: Vec<u8>,
    plaintext: Range<usize>,
    read_pos: usize,
    read_eof: bool,
    read_failed: bool,
}

impl<T> AltsRecordStream<T> {
    /// Creates a new record stream.
    ///
    /// * `key` - the key negotiated by the handshake.
    /// * `is_client` - whether this is the client side of the connection.
    /// * `frame_size` - the maximum size of frames to send, including the
    ///   header.
    /// * `leftover` - bytes received from the peer after the handshake that
    ///   belong to the record protocol.
    pub fn new(
        inner: T,
        key: &[u8; KEY_LEN],
        is_client: bool,
        frame_size: usize,
        leftover: &[u8],
    ) -> Self {
        let (out_dir, in_dir) = if is_client {
            (Direction::ClientToServer, Direction::ServerToClient)
        } else {
            (Direction::ServerToClient, Direction::ClientToServer)
        };
        let encrypter = Crypter::new(key, out_dir);
        let frame_size = frame_size.min(MAX_ALLOWED_FRAME_SIZE);
        assert!(frame_size > HEADER_LEN + encrypter.overhead());
        let max_plaintext_per_frame = frame_size - HEADER_LEN - encrypter.overhead();
        Self {
            inner,
            encrypter,
            max_plaintext_per_frame,
            write_buf: Vec::new(),
            write_pos: 0,
            write_failed: false,
            decrypter: Crypter::new(key, in_dir),
            read_buf: leftover.to_vec(),
            plaintext: 0..0,
            read_pos: 0,
            read_eof: false,
            read_failed: false,
        }
    }

    fn clear_read_buf(&mut self) {
        self.read_buf = Vec::new();
        self.plaintext = 0..0;
        self.read_pos = 0;
    }

    /// Prepares `read_buf` to receive more protected bytes from `inner`,
    /// compacting any unread tail to the start of the buffer and ensuring
    /// spare capacity (at least `INITIAL_READ_CAPACITY` when empty, or up to
    /// `MIN_READ_SIZE` capped at the remaining bytes of the current frame).
    fn prepare_read_buf(&mut self) {
        debug_assert!(self.plaintext.is_empty());
        let unread = self.read_buf.len() - self.read_pos;
        if unread == 0 {
            self.read_buf.clear();
            self.plaintext = 0..0;
            self.read_pos = 0;
            self.read_buf.reserve_exact(INITIAL_READ_CAPACITY);
            return;
        }
        // `decode_frame` already validated any present header before calling us.
        let frame_size = match parse_header(&self.read_buf[self.read_pos..]) {
            Ok(Some(size)) => size,
            _ => MAX_ALLOWED_FRAME_SIZE + LENGTH_FIELD_LEN,
        };
        let need = MIN_READ_SIZE.min(frame_size.saturating_sub(unread));
        if self.read_pos == 0 {
            self.read_buf.reserve(need);
        } else {
            // Avoiding copying twice, move unread bytes to the front of the buffer and reallocate
            // the buffer if it is too small.
            let min_cap = unread + need;
            if self.read_buf.capacity() < min_cap {
                let new_cap = self.read_buf.capacity().saturating_mul(2).max(min_cap);
                let mut buf = Vec::with_capacity(new_cap);
                buf.extend_from_slice(&self.read_buf[self.read_pos..]);
                self.read_buf = buf;
            } else {
                self.read_buf.copy_within(self.read_pos.., 0);
                self.read_buf.truncate(unread);
            }
            self.plaintext = 0..0;
            self.read_pos = 0;
        }
    }

    /// Attempts to decrypt one complete frame from `read_buf[read_pos..]` in
    /// place. Sets `plaintext` and returns `Ok(true)` on successful frame
    /// decode. Returns `Ok(false)` if more data is needed.
    fn decode_frame(&mut self) -> io::Result<bool> {
        let unread = &self.read_buf[self.read_pos..];
        let Some(frame_size) = parse_header(unread)? else {
            return Ok(false);
        };
        if unread.len() < frame_size {
            return Ok(false);
        }
        let body_start = self.read_pos + HEADER_LEN;
        let frame_end = self.read_pos + frame_size;
        let plaintext_len = self
            .decrypter
            .decrypt(&mut self.read_buf[body_start..frame_end])
            .map_err(crypt_err)?;
        self.read_pos = frame_end;
        if plaintext_len > 0 {
            debug_assert!(self.plaintext.is_empty());
            self.plaintext = body_start..body_start + plaintext_len;
        }
        Ok(true)
    }
}

impl<T: AsyncRead + Unpin> AsyncRead for AltsRecordStream<T> {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        if this.read_failed {
            return Poll::Ready(Err(invalid_data("ALTS connection failed")));
        }
        loop {
            if !this.plaintext.is_empty() {
                let n = this.plaintext.len().min(buf.remaining());
                buf.put_slice(&this.read_buf[this.plaintext.start..this.plaintext.start + n]);
                this.plaintext.start += n;
                return Poll::Ready(Ok(()));
            }
            if this.read_pos < this.read_buf.len() {
                match this.decode_frame() {
                    // An empty frame produces no plaintext; keep going.
                    Ok(true) => continue,
                    Ok(false) => {}
                    Err(e) => {
                        this.read_failed = true;
                        this.clear_read_buf();
                        return Poll::Ready(Err(e));
                    }
                }
            }
            if this.read_eof {
                if this.read_pos == this.read_buf.len() {
                    this.clear_read_buf();
                    return Poll::Ready(Ok(()));
                }
                this.read_failed = true;
                this.clear_read_buf();
                return Poll::Ready(Err(io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    "ALTS connection closed mid-frame",
                )));
            }
            this.prepare_read_buf();
            let start = this.read_buf.len();
            let spare = this.read_buf.spare_capacity_mut();
            let spare_ptr = spare.as_ptr();
            let mut read_buf = ReadBuf::uninit(spare);
            let res = Pin::new(&mut this.inner).poll_read(cx, &mut read_buf);
            // A misbehaving reader could replace the buffer; ensure it didn't.
            assert_eq!(read_buf.filled().as_ptr().cast(), spare_ptr);
            let filled = read_buf.filled().len();
            // SAFETY: `ReadBuf` guarantees its first `filled` bytes, which are
            // the first `filled` bytes of the spare capacity, are initialized.
            unsafe { this.read_buf.set_len(start + filled) };
            match res {
                Poll::Ready(Ok(())) => {
                    if filled == 0 {
                        this.read_eof = true;
                    }
                }
                Poll::Ready(Err(e)) => {
                    this.read_failed = true;
                    this.clear_read_buf();
                    return Poll::Ready(Err(e));
                }
                Poll::Pending => {
                    // Ideally we would always drop `read_buf` when idle, but
                    // `h2` polls the reader on any connection wakeup (e.g.
                    // writes), which makes repeatedly allocating and freeing
                    // `INITIAL_READ_CAPACITY` expensive. Only drop it if it
                    // grew beyond the initial size.
                    if this.read_pos == this.read_buf.len()
                        && this.read_buf.capacity() > INITIAL_READ_CAPACITY
                    {
                        this.clear_read_buf();
                    }
                    return Poll::Pending;
                }
            }
        }
    }
}

impl<T: AsyncWrite + Unpin> AltsRecordStream<T> {
    /// Writes buffered protected frame bytes to `inner` until the buffer is
    /// empty, releasing the buffer once drained.
    fn poll_drain(&mut self, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        if self.write_failed {
            return Poll::Ready(Err(invalid_data("ALTS connection failed")));
        }
        while self.write_pos < self.write_buf.len() {
            match Pin::new(&mut self.inner).poll_write(cx, &self.write_buf[self.write_pos..]) {
                Poll::Ready(Ok(0)) => {
                    self.write_failed = true;
                    self.write_buf = Vec::new();
                    self.write_pos = 0;
                    return Poll::Ready(Err(io::ErrorKind::WriteZero.into()));
                }
                Poll::Ready(Ok(n)) => self.write_pos += n,
                Poll::Ready(Err(e)) => {
                    self.write_failed = true;
                    self.write_buf = Vec::new();
                    self.write_pos = 0;
                    return Poll::Ready(Err(e));
                }
                Poll::Pending => return Poll::Pending,
            }
        }
        self.write_buf = Vec::new();
        self.write_pos = 0;
        Poll::Ready(Ok(()))
    }
}

impl<T: AsyncWrite + Unpin> AsyncWrite for AltsRecordStream<T> {
    fn poll_write(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        self.poll_write_vectored(cx, &[IoSlice::new(buf)])
    }

    fn poll_write_vectored(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        bufs: &[IoSlice<'_>],
    ) -> Poll<io::Result<usize>> {
        let this = self.get_mut();
        if this.write_failed {
            return Poll::Ready(Err(invalid_data("ALTS connection failed")));
        }
        let total = bufs
            .iter()
            .map(|b| b.len())
            .fold(0usize, usize::saturating_add);
        if total == 0 {
            return Poll::Ready(Ok(0));
        }
        ready!(this.poll_drain(cx))?;
        let frame_plaintext = total.min(this.max_plaintext_per_frame);
        let overhead = this.encrypter.overhead();
        let frame_len = TYPE_FIELD_LEN + frame_plaintext + overhead;
        let wire_len = LENGTH_FIELD_LEN + frame_len;
        if wire_len <= STACK_WRITE_BUF_SIZE {
            // Fast path: encrypt on the stack and write directly to `inner`,
            // spilling to `write_buf` only if `inner` cannot accept the whole
            // frame right away.
            let mut stack = [MaybeUninit::uninit(); STACK_WRITE_BUF_SIZE];
            let mut out = ReadBuf::uninit(&mut stack);
            out.put_slice(&(frame_len as u32).to_le_bytes());
            out.put_slice(&FRAME_TYPE.to_le_bytes());
            copy_slices(bufs, frame_plaintext, |s| out.put_slice(s));
            out.initialize_unfilled_to(overhead);
            out.advance(overhead);
            this.encrypter
                .encrypt(&mut out.filled_mut()[HEADER_LEN..], frame_plaintext)
                .map_err(|e| {
                    this.write_failed = true;
                    crypt_err(e)
                })?;
            let frame = out.filled();
            match Pin::new(&mut this.inner).poll_write(cx, frame) {
                Poll::Ready(Ok(0)) => {
                    this.write_failed = true;
                    Poll::Ready(Err(io::ErrorKind::WriteZero.into()))
                }
                Poll::Ready(Ok(written)) => {
                    if written < frame.len() {
                        this.write_buf = frame[written..].to_vec();
                        this.write_pos = 0;
                    }
                    Poll::Ready(Ok(frame_plaintext))
                }
                Poll::Ready(Err(e)) => {
                    this.write_failed = true;
                    Poll::Ready(Err(e))
                }
                Poll::Pending => {
                    this.write_buf = frame.to_vec();
                    this.write_pos = 0;
                    Poll::Ready(Ok(frame_plaintext))
                }
            }
        } else {
            // Heap fallback for frames larger than `STACK_WRITE_BUF_SIZE`. In
            // production `negotiated_frame_size` caps outgoing frames at
            // `MAX_FRAME_SIZE == STACK_WRITE_BUF_SIZE`, so this path is
            // currently only exercised by tests (or if `MAX_FRAME_SIZE` is
            // raised above `STACK_WRITE_BUF_SIZE`).
            let mut buf = Vec::with_capacity(wire_len);
            buf.extend_from_slice(&(frame_len as u32).to_le_bytes());
            buf.extend_from_slice(&FRAME_TYPE.to_le_bytes());
            copy_slices(bufs, frame_plaintext, |s| buf.extend_from_slice(s));
            buf.resize(wire_len, 0);
            this.encrypter
                .encrypt(&mut buf[HEADER_LEN..], frame_plaintext)
                .map_err(|e| {
                    this.write_failed = true;
                    crypt_err(e)
                })?;
            this.write_buf = buf;
            // Opportunistically write the frame now; if `inner` cannot accept
            // it all yet, the remainder stays buffered for the next write or
            // flush.
            let _ = this.poll_drain(cx)?;
            Poll::Ready(Ok(frame_plaintext))
        }
    }

    fn is_write_vectored(&self) -> bool {
        true
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        ready!(this.poll_drain(cx))?;
        Pin::new(&mut this.inner).poll_flush(cx)
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        ready!(this.poll_drain(cx))?;
        Pin::new(&mut this.inner).poll_shutdown(cx)
    }
}

#[cfg(test)]
mod tests {
    use tokio::io::AsyncReadExt as _;
    use tokio::io::AsyncWriteExt as _;
    use tokio::io::duplex;

    use super::*;

    const KEY: [u8; KEY_LEN] = [0x42; KEY_LEN];

    #[test]
    fn frame_size_negotiation() {
        assert_eq!(negotiated_frame_size(0), MIN_FRAME_SIZE);
        assert_eq!(negotiated_frame_size(1), MIN_FRAME_SIZE);
        assert_eq!(
            negotiated_frame_size(64 * 1024),
            (64 * 1024).clamp(MIN_FRAME_SIZE, MAX_FRAME_SIZE)
        );
        assert_eq!(negotiated_frame_size(u32::MAX), MAX_FRAME_SIZE);
    }

    #[tokio::test]
    async fn roundtrip_both_directions() {
        let (a, b) = duplex(4096);
        let mut client = AltsRecordStream::new(a, &KEY, true, MIN_FRAME_SIZE, &[]);
        let mut server = AltsRecordStream::new(b, &KEY, false, MIN_FRAME_SIZE, &[]);

        // Large enough to span many frames and exceed the duplex buffer.
        let data: Vec<u8> = (0..300_000u32).map(|i| (i % 251) as u8).collect();
        let expected = data.clone();
        let writer = tokio::spawn(async move {
            client.write_all(&data).await.unwrap();
            client.flush().await.unwrap();
            let mut reply = vec![0; 6];
            client.read_exact(&mut reply).await.unwrap();
            assert_eq!(&reply, b"thanks");
            client.shutdown().await.unwrap();
        });

        let mut got = vec![0; expected.len()];
        server.read_exact(&mut got).await.unwrap();
        assert_eq!(got, expected);
        server.write_all(b"thanks").await.unwrap();
        server.flush().await.unwrap();
        writer.await.unwrap();
    }

    #[tokio::test]
    async fn frames_respect_frame_size() {
        let (a, mut b) = duplex(1 << 20);
        let mut client = AltsRecordStream::new(a, &KEY, true, MIN_FRAME_SIZE, &[]);
        let overhead = client.encrypter.overhead();
        let data = vec![1u8; 3 * MIN_FRAME_SIZE];
        client.write_all(&data).await.unwrap();
        client.flush().await.unwrap();
        drop(client);

        let mut raw = Vec::new();
        b.read_to_end(&mut raw).await.unwrap();
        let mut total_plaintext = 0;
        let mut rest = &raw[..];
        while !rest.is_empty() {
            let len = u32::from_le_bytes(rest[..4].try_into().unwrap()) as usize;
            assert!(LENGTH_FIELD_LEN + len <= MIN_FRAME_SIZE);
            assert_eq!(u32::from_le_bytes(rest[4..8].try_into().unwrap()), 6);
            total_plaintext += len - TYPE_FIELD_LEN - overhead;
            rest = &rest[LENGTH_FIELD_LEN + len..];
        }
        assert_eq!(total_plaintext, data.len());
    }

    #[tokio::test]
    async fn vectored_writes() {
        let (a, b) = duplex(1 << 20);
        let mut client = AltsRecordStream::new(a, &KEY, true, MIN_FRAME_SIZE, &[]);
        let mut server = AltsRecordStream::new(b, &KEY, false, MIN_FRAME_SIZE, &[]);
        let bufs = [
            IoSlice::new(b"hello "),
            IoSlice::new(b""),
            IoSlice::new(b"vectored "),
            IoSlice::new(b"world"),
        ];
        let n = client.write_vectored(&bufs).await.unwrap();
        assert_eq!(n, 20);
        client.flush().await.unwrap();
        let mut got = vec![0; n];
        server.read_exact(&mut got).await.unwrap();
        assert_eq!(&got, b"hello vectored world");
    }

    #[tokio::test]
    async fn leftover_bytes_are_consumed_first() {
        // Produce protected bytes with a client, then hand some of them to the
        // server as handshake leftovers and the rest via the transport.
        let (a, mut b) = duplex(1 << 20);
        let mut client = AltsRecordStream::new(a, &KEY, true, MIN_FRAME_SIZE, &[]);
        client.write_all(b"first").await.unwrap();
        client.write_all(b"second").await.unwrap();
        client.flush().await.unwrap();
        drop(client);
        let mut raw = Vec::new();
        b.read_to_end(&mut raw).await.unwrap();

        let split = 7; // In the middle of the first frame.
        let (mut tx, rx) = duplex(1 << 20);
        tx.write_all(&raw[split..]).await.unwrap();
        drop(tx);
        let mut server = AltsRecordStream::new(rx, &KEY, false, MIN_FRAME_SIZE, &raw[..split]);
        let mut got = Vec::new();
        server.read_to_end(&mut got).await.unwrap();
        assert_eq!(&got, b"firstsecond");
    }

    #[tokio::test]
    async fn rejects_corrupted_frame() {
        let (a, mut b) = duplex(1 << 20);
        let mut client = AltsRecordStream::new(a, &KEY, true, MIN_FRAME_SIZE, &[]);
        client.write_all(b"secret").await.unwrap();
        client.flush().await.unwrap();
        drop(client);
        let mut raw = Vec::new();
        b.read_to_end(&mut raw).await.unwrap();
        raw[HEADER_LEN] ^= 0xff;

        let (mut tx, rx) = duplex(1 << 20);
        tx.write_all(&raw).await.unwrap();
        drop(tx);
        let mut server = AltsRecordStream::new(rx, &KEY, false, MIN_FRAME_SIZE, &[]);
        let mut got = Vec::new();
        let err = server.read_to_end(&mut got).await.unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidData);
        // The connection stays failed.
        assert!(server.read(&mut [0; 10]).await.is_err());
    }

    #[tokio::test]
    async fn rejects_bad_headers() {
        async fn read_raw(raw: &[u8]) -> io::Error {
            let (mut tx, rx) = duplex(1 << 20);
            tx.write_all(raw).await.unwrap();
            drop(tx);
            let mut server = AltsRecordStream::new(rx, &KEY, false, MIN_FRAME_SIZE, &[]);
            server.read_to_end(&mut Vec::new()).await.unwrap_err()
        }

        // Too small to contain the type field (rejected by `parse_header`).
        let mut raw = Vec::new();
        raw.extend_from_slice(&3u32.to_le_bytes());
        raw.extend_from_slice(&[0; 3]);
        assert_eq!(read_raw(&raw).await.kind(), io::ErrorKind::InvalidData);

        // Valid type, but payload is too small for the crypter (rejected by
        // `Crypter::decrypt`).
        let mut raw = Vec::new();
        raw.extend_from_slice(&19u32.to_le_bytes());
        raw.extend_from_slice(&FRAME_TYPE.to_le_bytes());
        raw.extend_from_slice(&[0; 15]);
        let err = read_raw(&raw).await;
        assert_eq!(err.kind(), io::ErrorKind::InvalidData);
        assert_eq!(
            err.get_ref().and_then(|e| e.downcast_ref::<CryptError>()),
            Some(&CryptError::TooShort)
        );

        // Too large.
        let raw = ((MAX_ALLOWED_FRAME_SIZE + 1) as u32).to_le_bytes();
        assert_eq!(read_raw(&raw).await.kind(), io::ErrorKind::InvalidData);

        // Wrong type.
        let mut raw = Vec::new();
        raw.extend_from_slice(&20u32.to_le_bytes());
        raw.extend_from_slice(&5u32.to_le_bytes());
        raw.extend_from_slice(&[0; 16]);
        assert_eq!(read_raw(&raw).await.kind(), io::ErrorKind::InvalidData);

        // Truncated frame.
        let mut raw = Vec::new();
        raw.extend_from_slice(&100u32.to_le_bytes());
        raw.extend_from_slice(&6u32.to_le_bytes());
        assert_eq!(read_raw(&raw).await.kind(), io::ErrorKind::UnexpectedEof);
    }

    #[tokio::test]
    async fn clean_eof() {
        let (tx, rx) = duplex(16);
        drop(tx);
        let mut server = AltsRecordStream::new(rx, &KEY, false, MIN_FRAME_SIZE, &[]);
        let mut got = Vec::new();
        assert_eq!(server.read_to_end(&mut got).await.unwrap(), 0);
    }

    #[tokio::test]
    async fn counter_overflow_fails_writes_persistently() {
        let (a, b) = duplex(1 << 20);
        let mut client = AltsRecordStream::new(a, &KEY, true, MIN_FRAME_SIZE, &[]);
        let mut server = AltsRecordStream::new(b, &KEY, false, MIN_FRAME_SIZE, &[]);
        client.encrypter.set_counter_before_overflow();
        server.decrypter.set_counter_before_overflow();

        // The last valid counter value succeeds.
        client.write_all(b"last").await.unwrap();

        // The next write overflows the counter and poisons the write side
        // without leaving any buffered bytes.
        let err = client.write(b"overflow").await.unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidData);
        assert_eq!(client.write_buf.capacity(), 0);

        // Subsequent writes, flushes, and shutdowns keep failing.
        assert_eq!(
            client.write(b"more").await.unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
        assert_eq!(
            client.flush().await.unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
        assert_eq!(
            client.shutdown().await.unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
        drop(client);

        let mut got = Vec::new();
        server.read_to_end(&mut got).await.unwrap();
        assert_eq!(&got, b"last");
    }

    #[tokio::test]
    async fn buffers_are_released_when_idle() {
        let (a, b) = duplex(1 << 20);
        let mut client = AltsRecordStream::new(a, &KEY, true, MAX_FRAME_SIZE, &[]);
        let mut server = AltsRecordStream::new(b, &KEY, false, MAX_FRAME_SIZE, &[]);

        let data = vec![0x5a; 3 * MAX_FRAME_SIZE];
        client.write_all(&data).await.unwrap();
        assert_eq!(client.write_buf.capacity(), 0);

        let mut got = vec![0; data.len()];
        server.read_exact(&mut got).await.unwrap();
        assert_eq!(got, data);
        assert!(server.plaintext.is_empty());

        // Polling for more data when idle keeps `INITIAL_READ_CAPACITY` (to
        // avoid thrashing on spurious wakeups), and EOF releases it.
        let waker = std::task::Waker::noop();
        let mut cx = Context::from_waker(waker);
        let mut scratch = [0u8; 16];
        let mut read_buf = ReadBuf::new(&mut scratch);
        assert!(
            Pin::new(&mut server)
                .poll_read(&mut cx, &mut read_buf)
                .is_pending()
        );
        assert_eq!(server.read_buf.capacity(), INITIAL_READ_CAPACITY);
        drop(client);
        assert_eq!(server.read(&mut [0u8; 1]).await.unwrap(), 0);
        assert_eq!(server.read_buf.capacity(), 0);

        // When the transport only accepts part of a write, only the unwritten
        // remainder of that single frame is buffered before backpressure is
        // applied, and the buffer is released once drained.
        let (a, b) = duplex(1);
        let mut blocked = AltsRecordStream::new(a, &KEY, true, MAX_FRAME_SIZE, &[]);
        let mut peer = AltsRecordStream::new(b, &KEY, false, MAX_FRAME_SIZE, &[]);
        let big = vec![0xab; 2 * MAX_FRAME_SIZE];
        let n = blocked.write(&big).await.unwrap();
        assert_eq!(n, blocked.max_plaintext_per_frame);
        assert_eq!(blocked.write_buf.len(), MAX_FRAME_SIZE - 1);
        assert_eq!(blocked.write_buf.capacity(), MAX_FRAME_SIZE - 1);
        assert!(
            Pin::new(&mut blocked)
                .poll_write(&mut cx, b"next")
                .is_pending()
        );
        let (flush_res, read_res) = tokio::join!(blocked.flush(), async {
            let mut out = vec![0; n];
            peer.read_exact(&mut out).await.map(|_| out)
        });
        flush_res.unwrap();
        assert_eq!(read_res.unwrap(), big[..n]);
        assert_eq!(blocked.write_buf.capacity(), 0);
        assert!(
            Pin::new(&mut peer)
                .poll_read(&mut cx, &mut read_buf)
                .is_pending()
        );
        assert_eq!(peer.read_buf.capacity(), INITIAL_READ_CAPACITY);
        assert!(peer.plaintext.is_empty());
    }

    #[tokio::test]
    async fn large_frames_and_bounded_read_buf_growth() {
        let waker = std::task::Waker::noop();
        let mut cx = Context::from_waker(waker);
        let mut small = [0u8; 64];
        let mut read_buf = ReadBuf::new(&mut small);

        // A 16 KiB + 4 frame (as sent by gRPC C++) fits in `INITIAL_READ_CAPACITY`
        // in a single read without reallocating.
        let (a, b) = duplex(1 << 20);
        let mut client =
            AltsRecordStream::new(a, &KEY, true, MAX_FRAME_SIZE + LENGTH_FIELD_LEN, &[]);
        let mut server = AltsRecordStream::new(b, &KEY, false, MAX_FRAME_SIZE, &[]);
        let payload = vec![0x33; client.max_plaintext_per_frame];
        client.write_all(&payload).await.unwrap();
        let mut got = vec![0; payload.len()];
        server.read_exact(&mut got).await.unwrap();
        assert_eq!(got, payload);
        assert_eq!(server.read_buf.capacity(), INITIAL_READ_CAPACITY);
        assert!(
            Pin::new(&mut server)
                .poll_read(&mut cx, &mut read_buf)
                .is_pending()
        );
        assert_eq!(server.read_buf.capacity(), INITIAL_READ_CAPACITY);

        // Frames larger than 16 KiB exercise both the heap write fallback and
        // multi-chunk `read_buf` growth, and `read_buf` is released once idle.
        let (a, b) = duplex(1 << 20);
        let mut client = AltsRecordStream::new(a, &KEY, true, 128 * 1024, &[]);
        let mut server = AltsRecordStream::new(b, &KEY, false, MAX_FRAME_SIZE, &[]);
        let big_frame_plain = client.max_plaintext_per_frame;
        let payload: Vec<u8> = (0..300_000u32).map(|i| (i % 251) as u8).collect();
        let expected = payload.clone();
        let writer = tokio::spawn(async move {
            client.write_all(&payload).await.unwrap();
            client.flush().await.unwrap();
            assert_eq!(client.write_buf.capacity(), 0);
        });
        let mut got = vec![0; expected.len()];
        server
            .read_exact(&mut got[..big_frame_plain])
            .await
            .unwrap();
        assert_eq!(&got[..big_frame_plain], &expected[..big_frame_plain]);
        server
            .read_exact(&mut got[big_frame_plain..])
            .await
            .unwrap();
        assert_eq!(got, expected);
        writer.await.unwrap();
        assert_eq!(server.read(&mut [0u8; 1]).await.unwrap(), 0);
        assert_eq!(server.read_buf.capacity(), 0);

        // Write a 128 KiB frame followed by a small partial frame, then verify
        // that preparing for the next read compacts the partial tail to offset 0.
        let (raw_tx, rx) = duplex(1 << 20);
        let mut big_writer = AltsRecordStream::new(raw_tx, &KEY, true, 128 * 1024, &[]);
        let big_payload = vec![0x77; big_writer.max_plaintext_per_frame];
        big_writer.write_all(&big_payload).await.unwrap();
        big_writer.flush().await.unwrap();
        let mut raw_tx = big_writer.inner;
        let mut partial_header = [0u8; HEADER_LEN + 2];
        partial_header[..4].copy_from_slice(&100u32.to_le_bytes());
        partial_header[4..8].copy_from_slice(&FRAME_TYPE.to_le_bytes());
        raw_tx.write_all(&partial_header).await.unwrap();

        let mut compact_server = AltsRecordStream::new(rx, &KEY, false, MAX_FRAME_SIZE, &[]);
        let mut out = vec![0; big_payload.len()];
        compact_server.read_exact(&mut out).await.unwrap();
        assert_eq!(out, big_payload);
        assert!(
            Pin::new(&mut compact_server)
                .poll_read(&mut cx, &mut read_buf)
                .is_pending()
        );
        assert_eq!(compact_server.read_pos, 0);
        assert_eq!(compact_server.read_buf.len(), partial_header.len());

        // A small frame followed immediately by a larger frame exercises the
        // `read_pos > 0` realloc-and-copy path in `prepare_read_buf`.
        let (a, b) = duplex(1 << 20);
        let mut grow_client = AltsRecordStream::new(a, &KEY, true, 32 * 1024, &[]);
        let mut grow_server = AltsRecordStream::new(b, &KEY, false, MAX_FRAME_SIZE, &[]);
        let small_msg = vec![0x11; 64];
        let large_msg = vec![0x22; grow_client.max_plaintext_per_frame];
        grow_client.write_all(&small_msg).await.unwrap();
        grow_client.write_all(&large_msg).await.unwrap();
        grow_client.flush().await.unwrap();
        let mut got_small = vec![0; small_msg.len()];
        let mut got_large = vec![0; large_msg.len()];
        grow_server.read_exact(&mut got_small).await.unwrap();
        grow_server.read_exact(&mut got_large).await.unwrap();
        assert_eq!(got_small, small_msg);
        assert_eq!(got_large, large_msg);

        // A max-size 1 MiB frame arriving in small chunks must not double
        // `read_buf` to 2 MiB near the end of the frame.
        let (a, b) = duplex(4096);
        let mut max_client = AltsRecordStream::new(
            a,
            &KEY,
            true,
            MAX_ALLOWED_FRAME_SIZE + LENGTH_FIELD_LEN,
            &[],
        );
        let mut max_server = AltsRecordStream::new(b, &KEY, false, MAX_FRAME_SIZE, &[]);
        let max_payload = vec![0x55; max_client.max_plaintext_per_frame];
        let max_expected = max_payload.clone();
        let max_writer = tokio::spawn(async move {
            max_client.write_all(&max_payload).await.unwrap();
            max_client.flush().await.unwrap();
            max_client
        });
        let mut max_got = vec![0; max_expected.len()];
        max_server.read_exact(&mut max_got).await.unwrap();
        assert_eq!(max_got, max_expected);
        assert!(
            max_server.read_buf.capacity() <= INITIAL_READ_CAPACITY * 64,
            "unexpected capacity {}",
            max_server.read_buf.capacity()
        );
        let _max_client = max_writer.await.unwrap();
        assert!(
            Pin::new(&mut max_server)
                .poll_read(&mut cx, &mut read_buf)
                .is_pending()
        );
        assert_eq!(max_server.read_buf.capacity(), 0);

        // Receiving only the 8-byte header of a 1 MiB frame must not allocate
        // 1 MiB upfront.
        let (mut tx, rx) = duplex(1024);
        let mut header = [0u8; HEADER_LEN];
        header[..4].copy_from_slice(&(MAX_ALLOWED_FRAME_SIZE as u32).to_le_bytes());
        header[4..8].copy_from_slice(&FRAME_TYPE.to_le_bytes());
        tx.write_all(&header).await.unwrap();
        let mut server = AltsRecordStream::new(rx, &KEY, false, MAX_FRAME_SIZE, &[]);
        assert!(
            Pin::new(&mut server)
                .poll_read(&mut cx, &mut read_buf)
                .is_pending()
        );
        assert_eq!(server.read_buf.len() - server.read_pos, HEADER_LEN);
        assert_eq!(server.read_buf.capacity(), INITIAL_READ_CAPACITY);
        drop(tx);
        assert_eq!(
            server
                .read_to_end(&mut Vec::new())
                .await
                .unwrap_err()
                .kind(),
            io::ErrorKind::UnexpectedEof
        );
    }

    #[tokio::test]
    async fn back_to_back_frames_do_not_grow_read_buf() {
        let (a, b) = duplex(1 << 20);
        let mut client = AltsRecordStream::new(a, &KEY, true, MAX_FRAME_SIZE, &[]);
        let mut server = AltsRecordStream::new(b, &KEY, false, MAX_FRAME_SIZE, &[]);

        let frame_plain = client.max_plaintext_per_frame;
        let data: Vec<u8> = (0..4 * frame_plain).map(|i| (i % 251) as u8).collect();
        client.write_all(&data).await.unwrap();
        client.flush().await.unwrap();

        let mut got = vec![0; frame_plain];
        for i in 0..4 {
            server.read_exact(&mut got).await.unwrap();
            assert_eq!(got, data[i * frame_plain..(i + 1) * frame_plain]);
            assert_eq!(server.read_buf.capacity(), INITIAL_READ_CAPACITY);
            if i < 3 {
                assert_eq!(server.read_buf.len() - server.read_pos, LENGTH_FIELD_LEN);
            } else {
                assert_eq!(server.read_buf.len() - server.read_pos, 0);
            }
            assert!(server.plaintext.is_empty());
        }
        let waker = std::task::Waker::noop();
        let mut cx = Context::from_waker(waker);
        let mut small = [0u8; 16];
        let mut read_buf = ReadBuf::new(&mut small);
        assert!(
            Pin::new(&mut server)
                .poll_read(&mut cx, &mut read_buf)
                .is_pending()
        );
        assert_eq!(server.read_buf.capacity(), INITIAL_READ_CAPACITY);
    }
}
