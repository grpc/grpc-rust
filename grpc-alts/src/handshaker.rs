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

//! Drives an ALTS handshake by relaying handshake messages between the peer
//! and the ALTS handshaker service.

use std::sync::LazyLock;
use std::time::Duration;
use std::time::Instant;

use grpc::client::Channel;
use grpc::rt::GrpcRuntime;
use grpc_protobuf::client::CallBuilder as _;
use tokio::io::AsyncRead;
use tokio::io::AsyncReadExt as _;
use tokio::io::AsyncWrite;
use tokio::io::AsyncWriteExt as _;
use tokio::sync::Semaphore;

use crate::context::AltsContext;
use crate::context::RpcProtocolVersion;
use crate::context::RpcProtocolVersions;
use crate::crypt::KEY_LEN;
use crate::proto::grpc_gcp;
use crate::proto::grpc_gcp::handshaker_service_client::HandshakerServiceClient;
use crate::record;

/// The application protocol negotiated by ALTS for gRPC.
const APPLICATION_PROTOCOL: &str = "grpc";
/// The only record protocol supported by this implementation.
const RECORD_PROTOCOL: &str = "ALTSRP_GCM_AES128_REKEY";
/// The maximum time a handshake, including the handshaker service RPC, may
/// take.
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(20);
const MAX_CONCURRENT_HANDSHAKES_ENV_VAR: &str = "GRPC_ALTS_MAX_CONCURRENT_HANDSHAKES";
const DEFAULT_MAX_CONCURRENT_HANDSHAKES: usize = 100;
/// The size of the buffer used to read handshake messages from the peer.
const READ_CHUNK_SIZE: usize = 1024;
/// The maximum amount of unconsumed handshake data from the peer to buffer.
const MAX_BUFFERED_HANDSHAKE_BYTES: usize = 1024 * 1024;
/// The smallest frame size that may be negotiated, and the frame size used
/// when the peer does not advertise one.
const MIN_FRAME_SIZE: usize = 16 * 1024;
const _: () = assert!(MIN_FRAME_SIZE <= record::MAX_FRAME_SIZE);

/// The RPC protocol versions supported by this implementation.
fn local_rpc_protocol_versions() -> RpcProtocolVersions {
    let v = RpcProtocolVersion::new(2, 1);
    RpcProtocolVersions::new(v, v).unwrap()
}

fn parse_max_concurrent_handshakes(value: Option<&str>) -> usize {
    match value.map(str::parse::<usize>) {
        Some(Ok(n)) if n > 0 => n,
        _ => DEFAULT_MAX_CONCURRENT_HANDSHAKES,
    }
}

fn max_concurrent_handshakes() -> usize {
    parse_max_concurrent_handshakes(
        std::env::var(MAX_CONCURRENT_HANDSHAKES_ENV_VAR)
            .ok()
            .as_deref(),
    )
}

/// Limits the number of concurrent handshakes in the process to avoid
/// overloading the handshaker service.
fn handshake_semaphore(is_client: bool) -> &'static Semaphore {
    static CLIENT_SEMAPHORE: LazyLock<Semaphore> =
        LazyLock::new(|| Semaphore::new(max_concurrent_handshakes()));
    static SERVER_SEMAPHORE: LazyLock<Semaphore> =
        LazyLock::new(|| Semaphore::new(max_concurrent_handshakes()));
    if is_client {
        &CLIENT_SEMAPHORE
    } else {
        &SERVER_SEMAPHORE
    }
}

/// Parameters for the side of the handshake being performed.
#[derive(Debug, Clone)]
pub enum Side {
    Client {
        target_name: String,
        target_service_accounts: Vec<String>,
    },
    Server,
}

/// The outcome of a successful handshake.
pub struct HandshakeOutcome {
    pub key: [u8; KEY_LEN],
    pub context: AltsContext,
    /// The size of record protocol frames to send.
    pub frame_size: usize,
    /// Bytes received from the peer after the end of the handshake. These
    /// belong to the record protocol.
    pub leftover: Vec<u8>,
}

impl std::fmt::Debug for HandshakeOutcome {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Never print the key.
        f.debug_struct("HandshakeOutcome")
            .field("context", &self.context)
            .field("frame_size", &self.frame_size)
            .field("leftover_len", &self.leftover.len())
            .finish_non_exhaustive()
    }
}

fn start_client_req(
    target_name: &str,
    target_service_accounts: &[String],
) -> grpc_gcp::HandshakerReq {
    let mut req = grpc_gcp::HandshakerReq::new();
    let mut start = req.client_start_mut();
    start.set_handshake_security_protocol(grpc_gcp::HandshakeProtocol::Alts);
    start.application_protocols_mut().push(APPLICATION_PROTOCOL);
    start.record_protocols_mut().push(RECORD_PROTOCOL);
    start.set_rpc_versions(local_rpc_protocol_versions().to_proto());
    if !target_name.is_empty() {
        start.set_target_name(target_name);
    }
    for service_account in target_service_accounts {
        let mut identity = grpc_gcp::Identity::new();
        identity.set_service_account(service_account.as_str());
        start.target_identities_mut().push(identity);
    }
    start.set_max_frame_size(record::MAX_FRAME_SIZE as u32);
    req
}

fn start_server_req(in_bytes: &[u8]) -> grpc_gcp::HandshakerReq {
    let mut req = grpc_gcp::HandshakerReq::new();
    let mut start = req.server_start_mut();
    start.application_protocols_mut().push(APPLICATION_PROTOCOL);
    let mut params = grpc_gcp::ServerHandshakeParameters::new();
    params.record_protocols_mut().push(RECORD_PROTOCOL);
    start
        .handshake_parameters_mut()
        .insert(i32::from(grpc_gcp::HandshakeProtocol::Alts), params);
    start.set_in_bytes(in_bytes);
    start.set_rpc_versions(local_rpc_protocol_versions().to_proto());
    start.set_max_frame_size(record::MAX_FRAME_SIZE as u32);
    req
}

/// Reads at least one byte from `io` and appends it to `buf`.
async fn read_some<S: AsyncRead + Unpin>(io: &mut S, buf: &mut Vec<u8>) -> Result<(), String> {
    if buf.len() >= MAX_BUFFERED_HANDSHAKE_BYTES {
        return Err("ALTS handshake message from peer too large".to_string());
    }
    let mut chunk = [0u8; READ_CHUNK_SIZE];
    let n = io
        .read(&mut chunk)
        .await
        .map_err(|e| format!("failed to read ALTS handshake from peer: {e}"))?;
    if n == 0 {
        return Err("connection closed by peer during ALTS handshake".to_string());
    }
    buf.extend_from_slice(&chunk[..n]);
    Ok(())
}

/// Determines the size of the frames to send given the peer's advertised
/// maximum (`0` if the peer did not advertise one).
fn negotiated_frame_size(peer_max_frame_size: u32) -> usize {
    if peer_max_frame_size == 0 {
        // Frame size negotiation is not performed if the peer does not send a
        // max frame size (e.g. older peers).
        return MIN_FRAME_SIZE;
    }
    (peer_max_frame_size as usize).clamp(MIN_FRAME_SIZE, record::MAX_FRAME_SIZE)
}

/// Validates the handshaker service's result and extracts the outcome.
fn process_result(
    result: grpc_gcp::HandshakerResultView<'_>,
    leftover: Vec<u8>,
) -> Result<HandshakeOutcome, String> {
    let key_data = result.key_data();
    if key_data.len() < KEY_LEN {
        return Err("ALTS handshaker service returned insufficient key data".to_string());
    }
    let key: [u8; KEY_LEN] = key_data[..KEY_LEN].try_into().unwrap();
    let record_protocol = result.record_protocol().to_string();
    if record_protocol != RECORD_PROTOCOL {
        return Err(format!(
            "ALTS handshaker service negotiated unsupported record protocol {record_protocol:?}"
        ));
    }
    let Some(peer_versions) = RpcProtocolVersions::from_proto(result.peer_rpc_versions()) else {
        return Err("peer advertised invalid RPC protocol versions".to_string());
    };
    let local_versions = local_rpc_protocol_versions();
    if local_versions
        .highest_common_version(&peer_versions)
        .is_none()
    {
        return Err(format!(
            "local RPC protocol versions {local_versions} are not compatible with \
             peer RPC protocol versions {peer_versions}"
        ));
    }
    Ok(HandshakeOutcome {
        key,
        context: AltsContext::from_result(result, peer_versions),
        frame_size: negotiated_frame_size(result.max_frame_size()),
        leftover,
    })
}

/// Performs an ALTS handshake with the peer on `io`, using the handshaker
/// service reachable via `handshaker`.
pub async fn handshake<S>(
    io: &mut S,
    handshaker: &Channel,
    side: &Side,
    runtime: &GrpcRuntime,
) -> Result<HandshakeOutcome, String>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let is_client = matches!(side, Side::Client { .. });
    handshake_with_options(
        io,
        handshaker,
        side,
        runtime,
        handshake_semaphore(is_client),
        HANDSHAKE_TIMEOUT,
    )
    .await
}

async fn handshake_with_options<S>(
    io: &mut S,
    handshaker: &Channel,
    side: &Side,
    runtime: &GrpcRuntime,
    semaphore: &Semaphore,
    timeout: Duration,
) -> Result<HandshakeOutcome, String>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let deadline = runtime.now() + timeout;
    let sleep = runtime.sleep(timeout);
    tokio::select! {
        res = handshake_inner(io, handshaker, side, runtime, semaphore, deadline) => res,
        _ = sleep => Err("ALTS handshake timed out".to_string()),
    }
}

async fn handshake_inner<S>(
    io: &mut S,
    handshaker: &Channel,
    side: &Side,
    runtime: &GrpcRuntime,
    semaphore: &Semaphore,
    deadline: Instant,
) -> Result<HandshakeOutcome, String>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    // Unconsumed bytes received from the peer.
    let mut buf = Vec::new();
    // The request to send and the number of bytes from `buf` it contains.
    // For the server, wait for the client's first bytes before acquiring a
    // concurrency permit or opening a handshaker stream, so TCP health checks
    // or peers that haven't spoken yet do not consume handshaker concurrency.
    let (mut req, mut sent_len) = match side {
        Side::Client {
            target_name,
            target_service_accounts,
        } => (start_client_req(target_name, target_service_accounts), 0),
        Side::Server => {
            read_some(io, &mut buf).await?;
            (start_server_req(&buf), buf.len())
        }
    };

    let _permit = semaphore
        .acquire()
        .await
        .expect("semaphore is never closed");

    let remaining = deadline.saturating_duration_since(runtime.now());
    if remaining.is_zero() {
        return Err("ALTS handshake timed out".to_string());
    }
    let client = HandshakerServiceClient::new(handshaker.clone());
    let (mut tx, mut rx) = client.do_handshake().with_timeout(remaining).await;

    let outcome = loop {
        let resp = match tx.send(&req).await {
            Ok(()) => rx.recv().await,
            Err(_) => None,
        };
        let Some(resp) = resp else {
            // The stream ended; report its status.
            tx.close();
            let status = rx.status().await;
            return Err(format!(
                "ALTS handshaker service stream ended unexpectedly: {status:?}"
            ));
        };

        let status = resp.status();
        if status.code() != 0 {
            break Err(format!(
                "ALTS handshaker service error (code {}): {}",
                status.code(),
                status.details()
            ));
        }
        let consumed = resp.bytes_consumed() as usize;
        if consumed > sent_len {
            break Err("ALTS handshaker service consumed more bytes than were sent".to_string());
        }
        buf.drain(..consumed);

        let out_frames = resp.out_frames();
        if !out_frames.is_empty() {
            if let Err(e) = io.write_all(out_frames).await {
                break Err(format!("failed to write ALTS handshake to peer: {e}"));
            }
            if let Err(e) = io.flush().await {
                break Err(format!("failed to write ALTS handshake to peer: {e}"));
            }
        }

        if resp.has_result() {
            break process_result(resp.result(), std::mem::take(&mut buf));
        }

        if !out_frames.is_empty() || buf.is_empty() {
            // Wait for the peer's response (or more of its message).
            if let Err(e) = read_some(io, &mut buf).await {
                break Err(e);
            }
        } else if consumed == 0 {
            break Err("ALTS handshaker service did not consume any bytes".to_string());
        }
        req = grpc_gcp::HandshakerReq::new();
        req.next_mut().set_in_bytes(&buf);
        sent_len = buf.len();
    };

    // Half-close the stream and wait for the service to finish it cleanly
    // rather than cancelling it (keeping the semaphore permit until the RPC
    // completes).
    tx.close();
    let _ = rx.status().await;
    outcome
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use grpc::credentials::LocalChannelCredentials;
    use tokio::io::duplex;

    use super::*;

    fn dummy_channel(runtime: &GrpcRuntime) -> Channel {
        Channel::builder(
            "dns:///127.0.0.1:1",
            Arc::new(LocalChannelCredentials::new()),
            runtime.clone(),
        )
        .build()
    }

    #[test]
    fn frame_size_negotiation() {
        assert_eq!(negotiated_frame_size(0), MIN_FRAME_SIZE);
        assert_eq!(negotiated_frame_size(1), MIN_FRAME_SIZE);
        assert_eq!(
            negotiated_frame_size(64 * 1024),
            (64 * 1024).clamp(MIN_FRAME_SIZE, record::MAX_FRAME_SIZE)
        );
        assert_eq!(negotiated_frame_size(u32::MAX), record::MAX_FRAME_SIZE);
    }

    #[test]
    fn max_concurrent_handshakes() {
        assert_eq!(parse_max_concurrent_handshakes(None), 100);
        assert_eq!(parse_max_concurrent_handshakes(Some("10")), 10);
        assert_eq!(parse_max_concurrent_handshakes(Some("0")), 100);
        assert_eq!(parse_max_concurrent_handshakes(Some("-1")), 100);
        assert_eq!(parse_max_concurrent_handshakes(Some("abc")), 100);
        assert!(!std::ptr::eq(
            handshake_semaphore(true),
            handshake_semaphore(false)
        ));
    }

    #[tokio::test]
    async fn server_eof_does_not_acquire_semaphore() {
        let rt = grpc_tokio::runtime();
        let channel = dummy_channel(&rt);
        let sem = Semaphore::new(0);
        let (mut server_io, client_io) = duplex(64);
        drop(client_io);

        // Even with zero permits available, a peer closing before sending any
        // bytes (e.g. a TCP health check) fails immediately on EOF without
        // waiting on the semaphore.
        let err = handshake_with_options(
            &mut server_io,
            &channel,
            &Side::Server,
            &rt,
            &sem,
            Duration::from_secs(5),
        )
        .await
        .unwrap_err();
        assert!(err.contains("connection closed by peer"), "{err}");
    }

    #[tokio::test]
    async fn semaphore_acquisition_times_out() {
        let rt = grpc_tokio::runtime();
        let channel = dummy_channel(&rt);
        let sem = Semaphore::new(0);
        let timeout = Duration::from_millis(20);

        let (mut client_io, _server_io) = duplex(64);
        let client_side = Side::Client {
            target_name: String::new(),
            target_service_accounts: vec![],
        };
        let err =
            handshake_with_options(&mut client_io, &channel, &client_side, &rt, &sem, timeout)
                .await
                .unwrap_err();
        assert!(err.contains("timed out"), "{err}");

        let (mut server_io, mut client_io) = duplex(64);
        client_io.write_all(b"x").await.unwrap();
        let err =
            handshake_with_options(&mut server_io, &channel, &Side::Server, &rt, &sem, timeout)
                .await
                .unwrap_err();
        assert!(err.contains("timed out"), "{err}");
    }
}
