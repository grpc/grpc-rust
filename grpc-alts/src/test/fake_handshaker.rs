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

//! A fake ALTS handshaker service, served by grpc, for tests.
//!
//! The fake performs a trivial handshake with a fixed key:
//!
//! ```text
//! client                         server
//!   ---------- CLIENT_INIT ---------->
//!   <--------- SERVER_INIT -----------
//!   -------- CLIENT_FINISHED -------->
//! ```
//!
//! Handshake messages may arrive split across multiple requests, and any bytes
//! following a complete handshake message are left unconsumed.

use std::net::SocketAddr;
use std::net::TcpListener;
use std::sync::Arc;

use grpc::credentials::LocalServerCredentials;
use grpc::credentials::ServerCredentials;
use grpc::server::Http2Listener;
use grpc::server::Server;
use grpc_protobuf::server::GrpcStreamingRequest;
use grpc_protobuf::server::GrpcStreamingResponse;

use crate::proto::grpc_gcp;
use crate::proto::grpc_gcp::handshaker_service_server::HandshakerService;
use crate::proto::grpc_gcp::handshaker_service_server::HandshakerServiceServer;

const APPLICATION_PROTOCOL: &str = "grpc";
const RECORD_PROTOCOL: &str = "ALTSRP_GCM_AES128_REKEY";

pub const CLIENT_INIT: &[u8] = b"CLIENT_INIT";
pub const SERVER_INIT: &[u8] = b"SERVER_INIT";
pub const CLIENT_FINISHED: &[u8] = b"CLIENT_FINISHED";
pub const HANDSHAKE_ALERT: &[u8] = b"HANDSHAKE_ALERT";
pub const CLIENT_SERVICE_ACCOUNT: &str = "client@fake.iam.gserviceaccount.com";
pub const SERVER_SERVICE_ACCOUNT: &str = "server@fake.iam.gserviceaccount.com";
/// Longer than the ALTS key length so truncation is exercised.
pub const KEY_DATA: [u8; 48] = [0x5a; 48];

/// The state of one handshake (one `DoHandshake` stream).
enum State {
    /// Waiting for the first request.
    Start,
    /// Waiting for the given handshake message from the peer.
    Expecting {
        is_client: bool,
        expected: &'static [u8],
        received: Vec<u8>,
        max_frame_size: u32,
    },
    Done,
}

fn resp_with_status(code: u32, details: &str) -> grpc_gcp::HandshakerResp {
    let mut resp = grpc_gcp::HandshakerResp::new();
    resp.status_mut().set_code(code);
    resp.status_mut().set_details(details);
    resp
}

fn result(is_client: bool, max_frame_size: u32) -> grpc_gcp::HandshakerResult {
    let (local, peer) = if is_client {
        (CLIENT_SERVICE_ACCOUNT, SERVER_SERVICE_ACCOUNT)
    } else {
        (SERVER_SERVICE_ACCOUNT, CLIENT_SERVICE_ACCOUNT)
    };
    let mut result = grpc_gcp::HandshakerResult::new();
    result.set_application_protocol(APPLICATION_PROTOCOL);
    result.set_record_protocol(RECORD_PROTOCOL);
    result.set_key_data(&KEY_DATA[..]);
    result.peer_identity_mut().set_service_account(peer);
    result
        .peer_identity_mut()
        .attributes_mut()
        .insert("fake", "true");
    result.local_identity_mut().set_service_account(local);
    let mut peer_versions = result.peer_rpc_versions_mut();
    peer_versions.max_rpc_version_mut().set_major(2);
    peer_versions.max_rpc_version_mut().set_minor(1);
    peer_versions.min_rpc_version_mut().set_major(2);
    peer_versions.min_rpc_version_mut().set_minor(1);
    result.set_max_frame_size(max_frame_size);
    result
}

impl State {
    /// Processes `in_bytes` while waiting for a handshake message.
    fn process(&mut self, in_bytes: &[u8]) -> grpc_gcp::HandshakerResp {
        let State::Expecting {
            is_client,
            expected,
            received,
            max_frame_size,
        } = self
        else {
            return resp_with_status(9, "unexpected handshake message");
        };
        let needed = expected.len() - received.len();
        let consumed = needed.min(in_bytes.len());
        received.extend_from_slice(&in_bytes[..consumed]);
        let mut resp = grpc_gcp::HandshakerResp::new();
        resp.set_bytes_consumed(consumed as u32);
        if received.len() < expected.len() {
            // Need more data.
            return resp;
        }
        if received != expected {
            let mut resp =
                resp_with_status(3, &format!("unexpected handshake message {received:?}"));
            resp.set_out_frames(HANDSHAKE_ALERT);
            return resp;
        }
        let (is_client, max_frame_size) = (*is_client, *max_frame_size);
        if is_client {
            // Received SERVER_INIT.
            resp.set_out_frames(CLIENT_FINISHED);
            resp.set_result(result(true, max_frame_size));
            *self = State::Done;
        } else if *expected == CLIENT_INIT {
            resp.set_out_frames(SERVER_INIT);
            *self = State::Expecting {
                is_client,
                expected: CLIENT_FINISHED,
                received: Vec::new(),
                max_frame_size,
            };
        } else {
            // Received CLIENT_FINISHED.
            resp.set_result(result(false, max_frame_size));
            *self = State::Done;
        }
        resp
    }

    fn handle(&mut self, req: &grpc_gcp::HandshakerReq) -> grpc_gcp::HandshakerResp {
        use grpc_gcp::handshaker_req::ReqOneofOneof as Req;
        match (&*self, req.req_oneof()) {
            (State::Start, Req::ClientStart(start)) => {
                if start.handshake_security_protocol() != grpc_gcp::HandshakeProtocol::Alts
                    || !start
                        .application_protocols()
                        .iter()
                        .any(|p| p == APPLICATION_PROTOCOL)
                    || !start
                        .record_protocols()
                        .iter()
                        .any(|p| p == RECORD_PROTOCOL)
                {
                    return resp_with_status(3, "invalid client start request");
                }
                let targets: Vec<String> = start
                    .target_identities()
                    .iter()
                    .map(|i| i.service_account().to_string())
                    .collect();
                if !targets.is_empty() && !targets.iter().any(|t| t == SERVER_SERVICE_ACCOUNT) {
                    return resp_with_status(7, "peer does not match target service accounts");
                }
                *self = State::Expecting {
                    is_client: true,
                    expected: SERVER_INIT,
                    received: Vec::new(),
                    max_frame_size: start.max_frame_size(),
                };
                let mut resp = grpc_gcp::HandshakerResp::new();
                resp.set_out_frames(CLIENT_INIT);
                resp
            }
            (State::Start, Req::ServerStart(start)) => {
                let alts = i32::from(grpc_gcp::HandshakeProtocol::Alts);
                let Some(params) = start.handshake_parameters().get(alts) else {
                    return resp_with_status(3, "missing ALTS handshake parameters");
                };
                if !params
                    .record_protocols()
                    .iter()
                    .any(|p| p == RECORD_PROTOCOL)
                    || !start
                        .application_protocols()
                        .iter()
                        .any(|p| p == APPLICATION_PROTOCOL)
                {
                    return resp_with_status(3, "invalid server start request");
                }
                *self = State::Expecting {
                    is_client: false,
                    expected: CLIENT_INIT,
                    received: Vec::new(),
                    max_frame_size: start.max_frame_size(),
                };
                self.process(start.in_bytes())
            }
            (State::Start, Req::Next(next)) => resp_with_status(
                3,
                &format!(
                    "first request must be a start request; got next with {} bytes",
                    next.in_bytes().len()
                ),
            ),
            (State::Expecting { .. }, Req::Next(next)) => self.process(next.in_bytes()),
            _ => resp_with_status(9, "unexpected request"),
        }
    }
}

/// The fake `grpc.gcp.HandshakerService`.
#[derive(Clone, Default)]
pub struct FakeHandshakerService {
    /// If set, receives `true` when a `DoHandshake` stream ends via a clean
    /// client half-close and `false` if it ends with a stream error (e.g.,
    /// cancellation).
    stream_closed_cleanly: Option<tokio::sync::mpsc::UnboundedSender<bool>>,
}

#[grpc::async_trait]
impl HandshakerService for FakeHandshakerService {
    async fn do_handshake(
        &self,
        mut requests: GrpcStreamingRequest<grpc_gcp::HandshakerReq>,
        mut responses: GrpcStreamingResponse<'_, grpc_gcp::HandshakerResp>,
    ) -> grpc_protobuf::ServerStatus {
        let mut state = State::Start;
        let clean_close = loop {
            match requests.recv().await {
                Some(Ok(req)) => {
                    let resp = state.handle(&req);
                    if responses.send(&resp).await.is_err() {
                        break false;
                    }
                }
                Some(Err(_)) => break false,
                None => break true,
            }
        };
        if let Some(tx) = &self.stream_closed_cleanly {
            let _ = tx.send(clean_close);
        }
        Ok(())
    }
}

/// A running grpc server; stops serving when dropped.
pub struct TestServer {
    pub addr: SocketAddr,
    handle: tokio::task::JoinHandle<()>,
}

impl Drop for TestServer {
    fn drop(&mut self) {
        self.handle.abort();
    }
}

/// Starts `server` on a local port, securing connections with `creds`.
pub async fn start_server(server: Server, creds: Arc<dyn ServerCredentials>) -> TestServer {
    let socket = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = socket.local_addr().unwrap();
    let listener = Http2Listener::tcp(socket, creds, grpc_tokio::runtime())
        .unwrap()
        .build();
    let handle = tokio::spawn(async move {
        let _ = server.serve(listener).await;
    });
    TestServer { addr, handle }
}

/// Starts the fake handshaker service on a local port using plaintext
/// (local) credentials.
pub async fn start_fake_handshaker() -> TestServer {
    start_fake_handshaker_with_observer().await.0
}

/// Starts the fake handshaker service and returns a receiver that yields `true`
/// for each `DoHandshake` stream that ends via a clean client half-close and
/// `false` if it ends with a stream error.
pub async fn start_fake_handshaker_with_observer()
-> (TestServer, tokio::sync::mpsc::UnboundedReceiver<bool>) {
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    let service = FakeHandshakerService {
        stream_closed_cleanly: Some(tx),
    };
    let server = Server::builder()
        .add_service(HandshakerServiceServer::new(service))
        .build();
    (
        start_server(server, Arc::new(LocalServerCredentials::new())).await,
        rx,
    )
}
