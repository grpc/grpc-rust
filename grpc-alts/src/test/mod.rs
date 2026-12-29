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

//! Handshake tests using a fake ALTS handshaker service.

mod fake_handshaker;

use std::sync::Arc;

use grpc::client::Channel;
use grpc::credentials::LocalChannelCredentials;
use grpc::rt::GrpcRuntime;
use tokio::io::AsyncReadExt as _;
use tokio::io::AsyncWriteExt as _;
use tokio::io::duplex;

use self::fake_handshaker::*;
use crate::crypt::KEY_LEN;
use crate::handshaker;
use crate::handshaker::Side;
use crate::record::MAX_FRAME_SIZE;

fn runtime() -> GrpcRuntime {
    grpc_tokio::runtime()
}

fn handshaker_channel(fake: &TestServer, rt: &GrpcRuntime) -> Channel {
    Channel::builder(
        format!("dns:///{}", fake.addr),
        Arc::new(LocalChannelCredentials::new()),
        rt.clone(),
    )
    .build()
}

#[tokio::test]
async fn handshake_with_fragmented_messages() {
    let fake = start_fake_handshaker().await;
    let rt = runtime();
    let channel = handshaker_channel(&fake, &rt);

    // A tiny buffer forces handshake messages to be split across reads.
    let (mut client_io, mut server_io) = duplex(3);
    let client_side = Side::Client {
        target_name: "example.com:443".to_string(),
        target_service_accounts: vec![SERVER_SERVICE_ACCOUNT.to_string()],
    };
    let (client, server) = tokio::join!(
        handshaker::handshake(&mut client_io, &channel, &client_side, &rt),
        handshaker::handshake(&mut server_io, &channel, &Side::Server, &rt),
    );
    let client = client.unwrap();
    let server = server.unwrap();

    assert_eq!(client.key, KEY_DATA[..KEY_LEN]);
    assert_eq!(server.key, KEY_DATA[..KEY_LEN]);
    assert_eq!(client.frame_size, MAX_FRAME_SIZE);
    assert_eq!(server.frame_size, MAX_FRAME_SIZE);
    assert!(client.leftover.is_empty());
    assert!(server.leftover.is_empty());
    assert_eq!(
        client.context.peer_service_account(),
        SERVER_SERVICE_ACCOUNT
    );
    assert_eq!(
        server.context.peer_service_account(),
        CLIENT_SERVICE_ACCOUNT
    );
}

#[tokio::test]
async fn handshake_preserves_leftover_bytes() {
    let fake = start_fake_handshaker().await;
    let rt = runtime();
    let channel = handshaker_channel(&fake, &rt);

    // Act as the client manually, sending CLIENT_FINISHED together with
    // application data.
    let (mut client_io, mut server_io) = duplex(1024);
    let peer = async move {
        client_io.write_all(CLIENT_INIT).await.unwrap();
        let mut buf = vec![0; SERVER_INIT.len()];
        client_io.read_exact(&mut buf).await.unwrap();
        assert_eq!(buf, SERVER_INIT);
        client_io
            .write_all(&[CLIENT_FINISHED, b"leftover"].concat())
            .await
            .unwrap();
        client_io
    };
    let (_client_io, server) = tokio::join!(peer, async move {
        handshaker::handshake(&mut server_io, &channel, &Side::Server, &rt).await
    });
    assert_eq!(server.unwrap().leftover, b"leftover");
}

#[tokio::test]
async fn handshake_half_closes_stream_on_success_and_failure() {
    let (fake, mut stream_closed_cleanly) = start_fake_handshaker_with_observer().await;
    let rt = runtime();
    let channel = handshaker_channel(&fake, &rt);

    // 1. Successful handshake half-closes both client and server streams.
    let (mut client_io, mut server_io) = duplex(1024);
    let client_side = Side::Client {
        target_name: "example.com:443".to_string(),
        target_service_accounts: vec![SERVER_SERVICE_ACCOUNT.to_string()],
    };
    let (client, server) = tokio::join!(
        handshaker::handshake(&mut client_io, &channel, &client_side, &rt),
        handshaker::handshake(&mut server_io, &channel, &Side::Server, &rt),
    );
    client.unwrap();
    server.unwrap();
    assert_eq!(stream_closed_cleanly.recv().await, Some(true));
    assert_eq!(stream_closed_cleanly.recv().await, Some(true));

    // 2. Handshaker-reported error half-closes the stream.
    let (mut client_io, _server_io) = duplex(1024);
    let mismatch_side = Side::Client {
        target_name: "example.com:443".to_string(),
        target_service_accounts: vec!["someone-else@fake.iam.gserviceaccount.com".to_string()],
    };
    assert!(
        handshaker::handshake(&mut client_io, &channel, &mismatch_side, &rt)
            .await
            .is_err()
    );
    assert_eq!(stream_closed_cleanly.recv().await, Some(true));

    // 3. Peer EOF mid-handshake half-closes the stream.
    let (mut client_io, server_io) = duplex(1024);
    drop(server_io);
    let open_side = Side::Client {
        target_name: String::new(),
        target_service_accounts: vec![],
    };
    assert!(
        handshaker::handshake(&mut client_io, &channel, &open_side, &rt)
            .await
            .is_err()
    );
    assert_eq!(stream_closed_cleanly.recv().await, Some(true));
}

#[tokio::test]
async fn handshake_fails_on_peer_eof() {
    let fake = start_fake_handshaker().await;
    let rt = runtime();
    let channel = handshaker_channel(&fake, &rt);

    let (mut client_io, server_io) = duplex(1024);
    drop(server_io);
    let side = Side::Client {
        target_name: String::new(),
        target_service_accounts: vec![],
    };
    let err = handshaker::handshake(&mut client_io, &channel, &side, &rt)
        .await
        .unwrap_err();
    assert!(err.contains("ALTS handshake"), "{err}");
}

#[tokio::test]
async fn handshake_forwards_alert_on_error() {
    let fake = start_fake_handshaker().await;
    let rt = runtime();
    let channel = handshaker_channel(&format!("dns:///{}", fake.addr), &rt);

    let (mut client_io, mut server_io) = duplex(1024);
    client_io
        .write_all(&vec![b'X'; CLIENT_INIT.len()])
        .await
        .unwrap();
    let err = handshaker::handshake(&mut server_io, &channel, &Side::Server, &rt)
        .await
        .unwrap_err();
    assert!(err.contains("unexpected handshake message"), "{err}");
    drop(server_io);

    let mut alert = Vec::new();
    client_io.read_to_end(&mut alert).await.unwrap();
    assert_eq!(alert, HANDSHAKE_ALERT);
}
