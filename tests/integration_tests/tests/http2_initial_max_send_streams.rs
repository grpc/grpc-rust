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

use std::time::Duration;

use integration_tests::pb::{test1_client, test1_server, Input1, Output1};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    sync::oneshot,
};
use tonic::{
    transport::{Endpoint, Server},
    Request, Response, Status,
};

const H2_CLIENT_PREFACE: &[u8] = b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n";
const FRAME_DATA: u8 = 0x00;
const FRAME_HEADERS: u8 = 0x01;
const FRAME_SETTINGS: u8 = 0x04;
const FLAG_END_STREAM: u8 = 0x01;
const FLAG_END_HEADERS: u8 = 0x04;
const FLAG_ACK: u8 = 0x01;
const LARGE_PAYLOAD_BYTES: usize = 32 * 1024;
const BURST_PAYLOAD_BYTES: usize = 64 * 1024;
const IO_TIMEOUT: Duration = Duration::from_secs(5);
const PRE_SETTINGS_OBSERVE_WINDOW: Duration = Duration::from_millis(100);

#[tokio::test]
async fn zero_initial_max_send_streams_holds_request_frames_until_server_settings() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = format!("http://{}", listener.local_addr().unwrap());

    let server_task = tokio::spawn(async move {
        let (mut stream, _) = tokio::time::timeout(IO_TIMEOUT, listener.accept())
            .await
            .expect("timed out waiting for client connection")
            .expect("accept failed");

        read_client_preface(&mut stream).await;

        // First wait (with full IO_TIMEOUT) for the client's initial SETTINGS
        // frame, ensuring no request HEADERS/DATA precede it.
        loop {
            let (frame_type, flags, _stream_id, _payload) = read_frame(&mut stream).await;
            assert_no_request_frame(frame_type);
            if frame_type == FRAME_SETTINGS && (flags & FLAG_ACK) == 0 {
                break;
            }
        }

        // Only after receiving client SETTINGS, observe for a quiet window to
        // confirm the client holds HEADERS/DATA until server SETTINGS arrives.
        let deadline = tokio::time::Instant::now() + PRE_SETTINGS_OBSERVE_WINDOW;
        while let Some((frame_type, _flags, _stream_id, _payload)) =
            read_frame_until(&mut stream, deadline).await
        {
            assert_no_request_frame(frame_type);
        }

        // Send an empty initial server SETTINGS frame (omitting
        // SETTINGS_MAX_CONCURRENT_STREAMS) to verify h2 unblocks to unbounded,
        // plus SETTINGS ACK for the client's initial SETTINGS.
        write_frame(&mut stream, FRAME_SETTINGS, 0, 0, &[]).await;
        write_frame(&mut stream, FRAME_SETTINGS, FLAG_ACK, 0, &[]).await;

        let mut saw_settings_ack = false;
        let mut saw_headers_stream = None;
        let mut data_bytes = 0usize;
        let mut saw_end_stream = false;
        while !saw_end_stream {
            let (frame_type, flags, stream_id, payload) = read_frame(&mut stream).await;
            match frame_type {
                FRAME_SETTINGS if (flags & FLAG_ACK) != 0 => saw_settings_ack = true,
                FRAME_HEADERS => {
                    assert_eq!(stream_id, 1, "expected first client stream to have id 1");
                    assert!(saw_headers_stream.is_none(), "unexpected duplicate HEADERS");
                    saw_headers_stream = Some(stream_id);
                    if (flags & FLAG_END_STREAM) != 0 {
                        saw_end_stream = true;
                    }
                }
                FRAME_DATA => {
                    assert_eq!(
                        Some(stream_id),
                        saw_headers_stream,
                        "DATA frame arrived on unexpected stream {stream_id}"
                    );
                    data_bytes += payload.len();
                    if (flags & FLAG_END_STREAM) != 0 {
                        saw_end_stream = true;
                    }
                }
                _ => {}
            }
        }

        assert!(saw_settings_ack, "expected client SETTINGS ACK");
        let stream_id = saw_headers_stream.expect("expected HEADERS frame after server SETTINGS");
        assert!(
            data_bytes >= LARGE_PAYLOAD_BYTES,
            "expected full {LARGE_PAYLOAD_BYTES}-byte request payload, got {data_bytes}"
        );

        send_empty_grpc_ok_response(&mut stream, stream_id).await;
        let _ = stream.shutdown().await;
    });

    let channel = Endpoint::from_shared(addr)
        .unwrap()
        .http2_initial_max_send_streams(0)
        .connect_lazy();
    let mut client = test1_client::Test1Client::new(channel);
    let resp = tokio::time::timeout(
        IO_TIMEOUT,
        client.unary_call(Request::new(Input1 {
            buf: vec![0xAB; LARGE_PAYLOAD_BYTES],
        })),
    )
    .await
    .expect("RPC timed out waiting for response")
    .expect("RPC failed");
    assert!(resp.into_inner().buf.is_empty());

    server_task.await.unwrap();
}

#[tokio::test]
async fn default_allows_pre_settings_pipelining() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = format!("http://{}", listener.local_addr().unwrap());

    let server_task = tokio::spawn(async move {
        let (mut stream, _) = tokio::time::timeout(IO_TIMEOUT, listener.accept())
            .await
            .expect("timed out waiting for client connection")
            .expect("accept failed");

        read_client_preface(&mut stream).await;

        let mut saw_headers_stream = None;
        let mut saw_end_stream = false;
        while !saw_end_stream {
            let (frame_type, flags, stream_id, _payload) = read_frame(&mut stream).await;
            if frame_type == FRAME_HEADERS {
                saw_headers_stream = Some(stream_id);
                if (flags & FLAG_END_STREAM) != 0 {
                    saw_end_stream = true;
                }
            } else if frame_type == FRAME_DATA
                && saw_headers_stream == Some(stream_id)
                && (flags & FLAG_END_STREAM) != 0
            {
                saw_end_stream = true;
            }
        }
        let stream_id = saw_headers_stream
            .expect("expected pipelined HEADERS with default http2_initial_max_send_streams");

        // Send server SETTINGS + ACK and finish the RPC cleanly after draining
        // the request body so closing the socket never triggers TCP RST.
        write_frame(&mut stream, FRAME_SETTINGS, 0, 0, &[]).await;
        write_frame(&mut stream, FRAME_SETTINGS, FLAG_ACK, 0, &[]).await;
        send_empty_grpc_ok_response(&mut stream, stream_id).await;
        let _ = stream.shutdown().await;
    });

    let channel = Endpoint::from_shared(addr).unwrap().connect_lazy();
    let mut client = test1_client::Test1Client::new(channel);
    let resp = tokio::time::timeout(
        IO_TIMEOUT,
        client.unary_call(Request::new(Input1 {
            buf: vec![0x42; 1024],
        })),
    )
    .await
    .expect("pipelined RPC timed out")
    .expect("pipelined RPC failed");
    assert!(resp.into_inner().buf.is_empty());

    server_task.await.unwrap();
}

#[tokio::test]
async fn zero_initial_max_send_streams_fails_cleanly_when_server_closes_before_settings() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = format!("http://{}", listener.local_addr().unwrap());

    let server_task = tokio::spawn(async move {
        let (mut stream, _) = tokio::time::timeout(IO_TIMEOUT, listener.accept())
            .await
            .expect("timed out waiting for client connection")
            .expect("accept failed");

        read_client_preface(&mut stream).await;
        // Wait for the client's initial SETTINGS frame, then close without
        // sending server SETTINGS so the parked request must fail promptly.
        loop {
            let (frame_type, flags, _stream_id, _payload) = read_frame(&mut stream).await;
            assert_no_request_frame(frame_type);
            if frame_type == FRAME_SETTINGS && (flags & FLAG_ACK) == 0 {
                break;
            }
        }
        drop(stream);
    });

    let channel = Endpoint::from_shared(addr)
        .unwrap()
        .http2_initial_max_send_streams(0)
        .connect_lazy();
    let mut client = test1_client::Test1Client::new(channel);
    let res = tokio::time::timeout(
        IO_TIMEOUT,
        client.unary_call(Request::new(Input1 {
            buf: vec![0xCD; 1024],
        })),
    )
    .await
    .expect("parked RPC hung instead of failing on connection close");
    assert!(
        res.is_err(),
        "expected transport error when server closes before SETTINGS"
    );

    server_task.await.unwrap();
}

#[tokio::test]
async fn zero_initial_max_send_streams_handles_concurrent_large_rpcs_on_fresh_channel() {
    struct EchoSvc;

    #[tonic::async_trait]
    impl test1_server::Test1 for EchoSvc {
        type StreamCallStream = tokio_stream::wrappers::ReceiverStream<Result<Output1, Status>>;

        async fn unary_call(&self, req: Request<Input1>) -> Result<Response<Output1>, Status> {
            Ok(Response::new(Output1 {
                buf: req.into_inner().buf,
            }))
        }

        async fn stream_call(
            &self,
            _req: Request<Input1>,
        ) -> Result<Response<Self::StreamCallStream>, Status> {
            Err(Status::unimplemented("not used"))
        }
    }

    let (shutdown_tx, shutdown_rx) = oneshot::channel::<()>();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = format!("http://{}", listener.local_addr().unwrap());

    let server_task = tokio::spawn(async move {
        let incoming = tonic::transport::server::TcpIncoming::from(listener);
        Server::builder()
            .add_service(test1_server::Test1Server::new(EchoSvc))
            .serve_with_incoming_shutdown(incoming, async {
                let _ = shutdown_rx.await;
            })
            .await
            .unwrap();
    });

    let channel = Endpoint::from_shared(addr)
        .unwrap()
        .http2_initial_max_send_streams(0)
        .connect_lazy();
    let mut handles = Vec::new();
    for i in 0..8u8 {
        let mut client = test1_client::Test1Client::new(channel.clone());
        let expected = vec![i; BURST_PAYLOAD_BYTES];
        handles.push(tokio::spawn(async move {
            let resp = tokio::time::timeout(
                IO_TIMEOUT,
                client.unary_call(Request::new(Input1 {
                    buf: expected.clone(),
                })),
            )
            .await
            .expect("concurrent RPC timed out")
            .expect("concurrent RPC failed");
            assert_eq!(resp.into_inner().buf, expected);
        }));
    }

    for handle in handles {
        handle.await.unwrap();
    }

    let _ = shutdown_tx.send(());
    server_task.await.unwrap();
}

fn assert_no_request_frame(frame_type: u8) {
    assert_ne!(
        frame_type, FRAME_HEADERS,
        "client pipelined HEADERS before receiving server SETTINGS"
    );
    assert_ne!(
        frame_type, FRAME_DATA,
        "client pipelined DATA before receiving server SETTINGS"
    );
}

async fn read_client_preface(stream: &mut TcpStream) {
    let mut preface = [0u8; H2_CLIENT_PREFACE.len()];
    tokio::time::timeout(IO_TIMEOUT, stream.read_exact(&mut preface))
        .await
        .expect("timed out reading HTTP/2 client preface")
        .expect("failed reading HTTP/2 client preface");
    assert_eq!(&preface, H2_CLIENT_PREFACE);
}

async fn read_frame(stream: &mut TcpStream) -> (u8, u8, u32, Vec<u8>) {
    let mut header = [0u8; 9];
    tokio::time::timeout(IO_TIMEOUT, stream.read_exact(&mut header))
        .await
        .expect("timed out reading HTTP/2 frame header")
        .expect("failed reading HTTP/2 frame header");
    let len = ((header[0] as usize) << 16) | ((header[1] as usize) << 8) | (header[2] as usize);
    let frame_type = header[3];
    let flags = header[4];
    let stream_id = u32::from_be_bytes([header[5] & 0x7F, header[6], header[7], header[8]]);
    let mut payload = vec![0u8; len];
    if len > 0 {
        tokio::time::timeout(IO_TIMEOUT, stream.read_exact(&mut payload))
            .await
            .expect("timed out reading HTTP/2 frame payload")
            .expect("failed reading HTTP/2 frame payload");
    }
    (frame_type, flags, stream_id, payload)
}

async fn read_frame_until(
    stream: &mut TcpStream,
    deadline: tokio::time::Instant,
) -> Option<(u8, u8, u32, Vec<u8>)> {
    // Use `peek` so timing out is cancel-safe and never drops partial frame bytes.
    let mut one = [0u8; 1];
    match tokio::time::timeout_at(deadline, stream.peek(&mut one)).await {
        Ok(Ok(0)) => panic!("unexpected EOF waiting for HTTP/2 frame"),
        Ok(Ok(_)) => Some(read_frame(stream).await),
        Ok(Err(err)) => panic!("unexpected error peeking HTTP/2 frame: {err}"),
        Err(_) => None,
    }
}

async fn write_frame(
    stream: &mut TcpStream,
    frame_type: u8,
    flags: u8,
    stream_id: u32,
    payload: &[u8],
) {
    let len = payload.len();
    let mut frame = Vec::with_capacity(9 + len);
    frame.push(((len >> 16) & 0xFF) as u8);
    frame.push(((len >> 8) & 0xFF) as u8);
    frame.push((len & 0xFF) as u8);
    frame.push(frame_type);
    frame.push(flags);
    frame.extend_from_slice(&(stream_id & 0x7FFF_FFFF).to_be_bytes());
    frame.extend_from_slice(payload);
    stream.write_all(&frame).await.expect("write_frame failed");
    stream.flush().await.expect("flush failed");
}

fn encode_hpack_literal(out: &mut Vec<u8>, name: &[u8], value: &[u8]) {
    assert!(
        name.len() < 128 && value.len() < 128,
        "helper only supports single-byte HPACK string lengths"
    );
    out.push(0x00); // Literal Header Field without Indexing — New Name
    out.push(name.len() as u8);
    out.extend_from_slice(name);
    out.push(value.len() as u8);
    out.extend_from_slice(value);
}

async fn send_empty_grpc_ok_response(stream: &mut TcpStream, stream_id: u32) {
    // Response headers: `:status: 200` (static index 8 -> 0x88) + `content-type: application/grpc`.
    let mut resp_headers = vec![0x88];
    encode_hpack_literal(&mut resp_headers, b"content-type", b"application/grpc");
    write_frame(
        stream,
        FRAME_HEADERS,
        FLAG_END_HEADERS,
        stream_id,
        &resp_headers,
    )
    .await;

    // Empty gRPC length-prefixed protobuf message (compressed=0, length=0).
    write_frame(stream, FRAME_DATA, 0, stream_id, &[0, 0, 0, 0, 0]).await;

    // Trailers: `grpc-status: 0` with END_STREAM | END_HEADERS.
    let mut trailers = Vec::new();
    encode_hpack_literal(&mut trailers, b"grpc-status", b"0");
    write_frame(
        stream,
        FRAME_HEADERS,
        FLAG_END_STREAM | FLAG_END_HEADERS,
        stream_id,
        &trailers,
    )
    .await;
}
