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
    task::JoinHandle,
};
use tonic::{
    transport::{Endpoint, Server},
    Request, Response, Status,
};

const H2_CLIENT_PREFACE: &[u8] = b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n";
const FRAME_DATA: u8 = 0x00;
const FRAME_HEADERS: u8 = 0x01;
const FRAME_SETTINGS: u8 = 0x04;
const FLAG_ACK: u8 = 0x01;
const EMPTY_SETTINGS_FRAME: &[u8] = &[0, 0, 0, FRAME_SETTINGS, 0, 0, 0, 0, 0];
const BURST_PAYLOAD_BYTES: usize = 64 * 1024;
const IO_TIMEOUT: Duration = Duration::from_secs(5);
const PRE_SETTINGS_OBSERVE_WINDOW: Duration = Duration::from_millis(100);

#[tokio::test]
async fn zero_initial_max_send_streams_holds_request_frames_until_server_settings() {
    let (mut stream, rpc) = connect_raw(Some(0)).await;

    read_preface_and_client_settings(&mut stream).await;

    // Observe a quiet window to confirm HEADERS/DATA are held until server
    // SETTINGS arrives.
    let deadline = tokio::time::Instant::now() + PRE_SETTINGS_OBSERVE_WINDOW;
    while let Some((frame_type, _flags)) = read_frame_until(&mut stream, deadline).await {
        assert_no_request_frame(frame_type);
    }

    // Send an empty server SETTINGS frame (omitting MAX_CONCURRENT_STREAMS)
    // to verify h2 unblocks and sends the parked request.
    stream
        .write_all(EMPTY_SETTINGS_FRAME)
        .await
        .expect("failed writing server SETTINGS");
    read_until_headers(&mut stream).await;

    rpc.abort();
}

#[tokio::test]
async fn default_allows_pre_settings_pipelining() {
    let (mut stream, rpc) = connect_raw(None).await;

    read_client_preface(&mut stream).await;
    read_until_headers(&mut stream).await;

    rpc.abort();
}

#[tokio::test]
async fn zero_initial_max_send_streams_fails_cleanly_when_server_closes_before_settings() {
    let (mut stream, rpc) = connect_raw(Some(0)).await;

    read_preface_and_client_settings(&mut stream).await;
    drop(stream);

    let res = tokio::time::timeout(IO_TIMEOUT, rpc)
        .await
        .expect("parked RPC hung instead of failing on connection close")
        .unwrap();
    assert!(
        res.is_err(),
        "expected transport error when server closes before SETTINGS"
    );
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

async fn connect_raw(
    initial_max_send_streams: Option<usize>,
) -> (TcpStream, JoinHandle<Result<Response<Output1>, Status>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = format!("http://{}", listener.local_addr().unwrap());

    let mut endpoint = Endpoint::from_shared(addr).unwrap();
    if let Some(limit) = initial_max_send_streams {
        endpoint = endpoint.http2_initial_max_send_streams(limit);
    }
    let mut client = test1_client::Test1Client::new(endpoint.connect_lazy());
    let rpc = tokio::spawn(async move {
        client
            .unary_call(Request::new(Input1 {
                buf: vec![0xAB; 1024],
            }))
            .await
    });

    let (stream, _) = tokio::time::timeout(IO_TIMEOUT, listener.accept())
        .await
        .expect("timed out waiting for client connection")
        .expect("accept failed");
    (stream, rpc)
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

async fn read_preface_and_client_settings(stream: &mut TcpStream) {
    read_client_preface(stream).await;
    loop {
        let (frame_type, flags) = read_frame(stream).await;
        assert_no_request_frame(frame_type);
        if frame_type == FRAME_SETTINGS && (flags & FLAG_ACK) == 0 {
            return;
        }
    }
}

async fn read_until_headers(stream: &mut TcpStream) {
    tokio::time::timeout(IO_TIMEOUT, async {
        loop {
            let (frame_type, _flags) = read_frame(stream).await;
            if frame_type == FRAME_HEADERS {
                return;
            }
        }
    })
    .await
    .expect("timed out waiting for HTTP/2 HEADERS frame");
}

async fn read_frame(stream: &mut TcpStream) -> (u8, u8) {
    let mut header = [0u8; 9];
    tokio::time::timeout(IO_TIMEOUT, stream.read_exact(&mut header[..1]))
        .await
        .expect("timed out reading HTTP/2 frame header")
        .expect("failed reading HTTP/2 frame header");
    read_frame_tail(stream, header).await
}

async fn read_frame_tail(stream: &mut TcpStream, mut header: [u8; 9]) -> (u8, u8) {
    tokio::time::timeout(IO_TIMEOUT, stream.read_exact(&mut header[1..]))
        .await
        .expect("timed out reading HTTP/2 frame header")
        .expect("failed reading HTTP/2 frame header");
    let len = ((header[0] as usize) << 16) | ((header[1] as usize) << 8) | (header[2] as usize);
    if len > 0 {
        let mut payload = vec![0u8; len];
        tokio::time::timeout(IO_TIMEOUT, stream.read_exact(&mut payload))
            .await
            .expect("timed out reading HTTP/2 frame payload")
            .expect("failed reading HTTP/2 frame payload");
    }
    (header[3], header[4])
}

async fn read_frame_until(
    stream: &mut TcpStream,
    deadline: tokio::time::Instant,
) -> Option<(u8, u8)> {
    // Use a cancel-safe 1-byte `read` instead of `TcpStream::peek`, which loses
    // Windows read readiness after `WouldBlock` in mio < 1.1.0.
    let mut header = [0u8; 9];
    match tokio::time::timeout_at(deadline, stream.read(&mut header[..1])).await {
        Ok(Ok(0)) => panic!("unexpected EOF waiting for HTTP/2 frame"),
        Ok(Ok(_)) => Some(read_frame_tail(stream, header).await),
        Ok(Err(err)) => panic!("unexpected error reading HTTP/2 frame: {err}"),
        Err(_) => None,
    }
}
