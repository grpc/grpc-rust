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

use std::{io, sync::Arc, time::Duration};

use tokio::{
    io::AsyncReadExt,
    net::{TcpListener, TcpStream},
    sync::mpsc,
    time::timeout,
};
use tokio_rustls::{
    LazyConfigAcceptor, StartHandshake,
    rustls::{
        ServerConfig,
        server::{Acceptor, ClientHello, ResolvesServerCert},
        sign::CertifiedKey,
    },
};
use tower::ServiceExt;

use super::{BoxFuture, Change, Channel, ClientTlsConfig, Endpoint};
use crate::{
    Code, ConnectError, Status,
    body::Body,
    transport::{Certificate, Identity, service::tls},
};

// Self-contained ECDSA P-256 test CA and leaf certificate (SAN: localhost, 127.0.0.1;
// valid 2020-01-01 to 2120-01-01) so tests work offline and when packaged standalone.
const TEST_CA_PEM: &str = "\
-----BEGIN CERTIFICATE-----
MIIBdjCCARygAwIBAgIUJiyaIXiWeMninIfgoXnlR226JocwCgYIKoZIzj0EAwIw
GDEWMBQGA1UEAwwNdG9uaWMtdGVzdC1jYTAgFw0yMDAxMDEwMDAwMDBaGA8yMTIw
MDEwMTAwMDAwMFowGDEWMBQGA1UEAwwNdG9uaWMtdGVzdC1jYTBZMBMGByqGSM49
AgEGCCqGSM49AwEHA0IABAiu2ogElMhYPFM6rlCEyAdmyVVj0rQ1sKQe77fFoAt2
H+XmgQQ10CjW5J0SGhFK4VH676NzjSIFyVNHSPcvACajQjBAMA8GA1UdEwEB/wQF
MAMBAf8wDgYDVR0PAQH/BAQDAgEGMB0GA1UdDgQWBBTpKz8bZofIrDaHQqlyOd/B
Lfor8DAKBggqhkjOPQQDAgNIADBFAiAEYPhw5aeRnQErG77FpcpjRC4AlFEnHqrh
7S7ZleFg5gIhAILM5gUwz0jUpHI7XUu8vbRkj0xosKh3ODpRqUEGd7mO
-----END CERTIFICATE-----
";

const TEST_SERVER_CERT_PEM: &str = "\
-----BEGIN CERTIFICATE-----
MIIBwjCCAWmgAwIBAgIUK8cLn+OGBCBUJ7iCYBOTrmc50QYwCgYIKoZIzj0EAwIw
GDEWMBQGA1UEAwwNdG9uaWMtdGVzdC1jYTAgFw0yMDAxMDEwMDAwMDBaGA8yMTIw
MDEwMTAwMDAwMFowFDESMBAGA1UEAwwJbG9jYWxob3N0MFkwEwYHKoZIzj0CAQYI
KoZIzj0DAQcDQgAEmv4g5TFtw+jY9M8VfhY8Hu8qAUwirMIvl90JtCcM6nzr4Scb
mbXMjznJUc6B50qfK80oWV5K83hAJW5G/3ztO6OBkjCBjzAMBgNVHRMBAf8EAjAA
MA4GA1UdDwEB/wQEAwIHgDATBgNVHSUEDDAKBggrBgEFBQcDATAaBgNVHREEEzAR
gglsb2NhbGhvc3SHBH8AAAEwHQYDVR0OBBYEFEr7hW94wcipXN5Ihrn1pF3VhikM
MB8GA1UdIwQYMBaAFOkrPxtmh8isNodCqXI538Et+ivwMAoGCCqGSM49BAMCA0cA
MEQCICxgKaS0r0iKVqknTNRgR82XbEFEcS/2PkFRZ7UQCefRAiAp2cn167gCjCV2
tjmdrQmsHMFOFMqPgJgG8sJPVSPtOA==
-----END CERTIFICATE-----
";

const TEST_SERVER_KEY_PEM: &str = "\
-----BEGIN PRIVATE KEY-----
MIGHAgEAMBMGByqGSM49AgEGCCqGSM49AwEHBG0wawIBAQQgAaK5AnKGUr5QrnBI
VxFImRj1V63TvIn937oVyJ1X7uqhRANCAASa/iDlMW3D6Nj0zxV+Fjwe7yoBTCKs
wi+X3Qm0JwzqfOvhJxuZtcyPOclRzoHnSp8rzShZXkrzeEAlbkb/fO07
-----END PRIVATE KEY-----
";

fn test_server_config() -> Arc<ServerConfig> {
    let provider = tls::crypto_provider().expect("TLS crypto provider must be enabled");
    let identity = Identity::from_pem(TEST_SERVER_CERT_PEM, TEST_SERVER_KEY_PEM);
    let (certs, key) = tls::convert_identity_to_pki_types(&identity).unwrap();
    let mut config = ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(certs, key)
        .unwrap();
    config.alpn_protocols.push(tls::ALPN_H2.to_vec());
    Arc::new(config)
}

#[derive(Debug)]
struct RejectAllCertResolver;

impl ResolvesServerCert for RejectAllCertResolver {
    fn resolve(&self, _client_hello: ClientHello<'_>) -> Option<Arc<CertifiedKey>> {
        None
    }
}

fn rejecting_server_config() -> Arc<ServerConfig> {
    let provider = tls::crypto_provider().expect("TLS crypto provider must be enabled");
    let mut config = ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_cert_resolver(Arc::new(RejectAllCertResolver));
    config.alpn_protocols.push(tls::ALPN_H2.to_vec());
    Arc::new(config)
}

const WAIT: Duration = Duration::from_secs(2);
type Changes = mpsc::Sender<Change<u8, Endpoint>>;

async fn listener() -> TcpListener {
    TcpListener::bind("127.0.0.1:0").await.unwrap()
}

fn client_tls() -> ClientTlsConfig {
    ClientTlsConfig::new()
        .ca_certificate(Certificate::from_pem(TEST_CA_PEM))
        .domain_name("localhost")
}

fn endpoint(peer: &TcpListener) -> Endpoint {
    Endpoint::from_shared(format!("https://{}", peer.local_addr().unwrap()))
        .unwrap()
        .tls_config(client_tls())
        .unwrap()
}

// Hold the server at ClientHello, before any TLS response reaches the client.
async fn hello(peer: &TcpListener) -> StartHandshake<TcpStream> {
    let (tcp, _) = peer.accept().await.unwrap();
    LazyConfigAcceptor::new(Acceptor::default(), tcp)
        .await
        .unwrap()
}

// Borrow rather than move the socket so we can observe EOF without replying.
async fn stalled(peer: &TcpListener) -> TcpStream {
    let (mut tcp, _) = peer.accept().await.unwrap();
    LazyConfigAcceptor::new(Acceptor::default(), &mut tcp)
        .await
        .unwrap();
    tcp
}

fn assert_closed(result: io::Result<usize>) {
    match result {
        Ok(0) => {}
        Err(e)
            if matches!(
                e.kind(),
                io::ErrorKind::ConnectionReset
                    | io::ErrorKind::BrokenPipe
                    | io::ErrorKind::UnexpectedEof
            ) => {}
        other => panic!("expected the peer to close the socket, got {other:?}"),
    }
}

async fn closed(mut tcp: TcpStream) {
    assert_closed(
        timeout(Duration::from_secs(1), tcp.read(&mut [0]))
            .await
            .expect("socket still open"),
    );
}

// Return only once the client has completed TLS and sent the HTTP/2 preface.
// This serves exactly one connection: a redial cannot satisfy a reuse check.
async fn serve(
    start: StartHandshake<TcpStream>,
    label: &'static str,
) -> tokio::task::JoinHandle<()> {
    let tls = start.into_stream(test_server_config()).await.unwrap();
    assert_eq!(tls.get_ref().1.alpn_protocol(), Some(tls::ALPN_H2));
    let mut conn = h2::server::handshake(tls).await.unwrap();
    tokio::spawn(async move {
        while let Some(Ok((_, mut respond))) = conn.accept().await {
            let response = http::Response::builder()
                .header("content-type", "application/grpc")
                .header("x-test-peer", label)
                .body(())
                .unwrap();
            respond.send_response(response, true).unwrap();
        }
    })
}

async fn rpc(channel: Channel) -> Result<http::Response<Body>, crate::transport::Error> {
    channel.oneshot(http::Request::new(Body::empty())).await
}

fn assert_peer(response: http::Response<Body>, peer: &str) {
    assert_eq!(response.status(), http::StatusCode::OK);
    assert_eq!(response.headers()["x-test-peer"], peer);
}

fn assert_connect_error(err: crate::transport::Error) -> Status {
    use std::error::Error;
    let status = Status::from_error(Box::new(err));
    assert_eq!(status.code(), Code::Unavailable);
    assert!(!status.message().contains("channel closed"));
    let mut cause = status.source();
    while let Some(e) = cause {
        if e.is::<ConnectError>() {
            return status;
        }
        cause = e.source();
    }
    panic!("expected ConnectError, got {status:?}");
}

// Ensure both handshakes started under real demand, but release only the first.
async fn first_rpc<T>(
    second: Endpoint,
    second_hello: impl Future<Output = T>,
) -> (Channel, Changes, T) {
    let first = listener().await;
    let (channel, tx) = Channel::balance_channel(4);
    tx.send(Change::Insert(0, endpoint(&first))).await.unwrap();
    tx.send(Change::Insert(1, second)).await.unwrap();
    let call = tokio::spawn(rpc(channel.clone()));
    let (a, b) = tokio::join!(hello(&first), second_hello);
    serve(a, "first").await;
    assert_peer(call.await.unwrap().unwrap(), "first");
    (channel, tx, b)
}

#[test]
fn dropping_eager_connect_closes_socket_without_resuming_runtime() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let mut peer = runtime.block_on(async {
        let listener = listener().await;
        let endpoint = endpoint(&listener);
        tokio::select! {
            result = endpoint.connect() => panic!("connect finished before ServerHello: {result:?}"),
            peer = timeout(WAIT, stalled(&listener)) => peer.unwrap().into_std().unwrap(),
        }
    });

    // A synchronous caller may not call block_on again. Don't drive the runtime
    // while checking that cancelling connect dropped its socket.
    peer.set_nonblocking(false).unwrap();
    peer.set_read_timeout(Some(Duration::from_secs(1))).unwrap();
    assert_closed(std::io::Read::read(&mut peer, &mut [0]));
}

struct QueueExecutor(mpsc::UnboundedSender<BoxFuture<'static, ()>>);

impl hyper::rt::Executor<BoxFuture<'static, ()>> for QueueExecutor {
    fn execute(&self, task: BoxFuture<'static, ()>) {
        self.0.send(task).unwrap();
    }
}

#[tokio::test]
async fn standalone_lazy_connect_runs_in_buffer_worker() {
    let peer = listener().await;
    let (tx, mut tasks) = mpsc::unbounded_channel();
    let channel = endpoint(&peer).executor(QueueExecutor(tx)).connect_lazy();
    // Run just the buffer worker. It must reach ClientHello without another task.
    let worker = tokio::spawn(tasks.try_recv().unwrap());
    let call = tokio::spawn(rpc(channel));
    tokio::select! {
        _ = tasks.recv() => panic!("standalone lazy connect spawned a task"),
        socket = timeout(WAIT, stalled(&peer)) => drop(socket.unwrap()),
    }
    assert_connect_error(timeout(WAIT, call).await.unwrap().unwrap().unwrap_err());
    timeout(WAIT, worker).await.unwrap().unwrap();
}

#[tokio::test]
async fn balanced_connect_uses_endpoint_executor_only_on_demand() {
    let peer = listener().await;
    let (sender, mut tasks) = mpsc::unbounded_channel();
    let (channel, tx) = Channel::balance_channel(1);
    tx.send(Change::Insert(
        0u8,
        endpoint(&peer).executor(QueueExecutor(sender)),
    ))
    .await
    .unwrap();
    tokio::task::yield_now().await;
    assert!(tasks.is_empty());
    let call = tokio::spawn(rpc(channel));
    // Losing the connect task must wake the caller, not leave it pending or redial.
    drop(timeout(WAIT, tasks.recv()).await.unwrap().unwrap());
    let err = timeout(WAIT, call).await.unwrap().unwrap().unwrap_err();
    let status = assert_connect_error(err);
    assert_eq!(status.message(), "connect task closed before completing");
    assert!(tasks.is_empty());
}

#[tokio::test]
async fn pending_handshake_finishes_without_next_rpc() {
    let second = listener().await;
    let (channel, tx, start) = timeout(WAIT, first_rpc(endpoint(&second), hello(&second)))
        .await
        .unwrap();
    // No second RPC or discovery update until the server has observed HTTP/2.
    let _server = timeout(Duration::from_secs(1), serve(start, "second"))
        .await
        .expect("idle handshake stalled");
    drop(second);
    tx.send(Change::Remove(0)).await.unwrap();
    assert_peer(
        timeout(WAIT, rpc(channel)).await.unwrap().unwrap(),
        "second",
    );
}

#[tokio::test]
async fn dropping_last_channel_cancels_pending_handshake() {
    let second = listener().await;
    let (channel, _tx, tcp) = timeout(WAIT, first_rpc(endpoint(&second), stalled(&second)))
        .await
        .unwrap();
    drop(channel);
    closed(tcp).await;
}

#[tokio::test]
async fn same_key_insert_replaces_and_cancels_pending_handshake() {
    let old = listener().await;
    let replacement = listener().await;
    let (channel, tx) = Channel::balance_channel(2);
    tx.send(Change::Insert(0u8, endpoint(&old))).await.unwrap();
    let call = tokio::spawn(rpc(channel));
    let tcp = timeout(WAIT, stalled(&old)).await.unwrap();
    tx.send(Change::Insert(0, endpoint(&replacement)))
        .await
        .unwrap();
    let start = timeout(WAIT, hello(&replacement)).await.unwrap();
    closed(tcp).await;
    let _server = timeout(WAIT, serve(start, "replacement")).await.unwrap();
    assert_peer(
        timeout(WAIT, call).await.unwrap().unwrap().unwrap(),
        "replacement",
    );
}

#[tokio::test]
async fn late_completion_cannot_serve_after_same_key_replacement() {
    let old = listener().await;
    let replacement = listener().await;
    let (channel, tx, start) = timeout(WAIT, first_rpc(endpoint(&old), hello(&old)))
        .await
        .unwrap();
    // Queue the replacement while idle. The old handshake finishes before
    // Balance consumes the update, leaving its result waiting in the receiver.
    tx.send(Change::Remove(0)).await.unwrap();
    tx.send(Change::Insert(1, endpoint(&replacement)))
        .await
        .unwrap();
    let old_server = timeout(WAIT, serve(start, "old")).await.unwrap();
    let call = tokio::spawn(rpc(channel.clone()));
    timeout(WAIT, async {
        let start = hello(&replacement).await;
        old_server.await.unwrap();
        serve(start, "replacement").await;
        assert_peer(call.await.unwrap().unwrap(), "replacement");
        assert_peer(rpc(channel).await.unwrap(), "replacement");
    })
    .await
    .expect("replacement did not retire the old connection");
}

#[tokio::test]
async fn idle_tls_timeout_is_reported_once_then_redials() {
    let second = listener().await;
    let deadline = Duration::from_secs(60);
    let ep = endpoint(&second)
        .tls_config(client_tls().timeout(deadline))
        .unwrap();
    let (channel, tx, tcp) = timeout(WAIT, first_rpc(ep, stalled(&second)))
        .await
        .unwrap();
    tokio::time::pause();
    tokio::time::advance(deadline).await;
    tokio::time::resume();
    closed(tcp).await;
    tx.send(Change::Remove(0)).await.unwrap();
    let err = timeout(WAIT, rpc(channel.clone()))
        .await
        .unwrap()
        .unwrap_err();
    let status = assert_connect_error(err);
    assert_eq!(
        status.message(),
        tls::TlsError::HandshakeTimeout.to_string()
    );
    timeout(WAIT, async {
        let call = tokio::spawn(rpc(channel));
        serve(hello(&second).await, "recovered").await;
        assert_peer(call.await.unwrap().unwrap(), "recovered");
    })
    .await
    .expect("did not redial after TLS timeout");
}

#[tokio::test]
async fn all_peers_rejecting_tls_wakes_caller_with_transport_error() {
    let peer = listener().await;
    let (channel, tx) = Channel::balance_channel(2);
    for key in 0u8..2 {
        tx.send(Change::Insert(key, endpoint(&peer))).await.unwrap();
    }
    timeout(WAIT, async {
        let call = tokio::spawn(rpc(channel));
        let (a, b) = tokio::join!(hello(&peer), hello(&peer));
        let config = rejecting_server_config();
        let (a, b) = tokio::join!(a.into_stream(config.clone()), b.into_stream(config));
        assert!(a.is_err() && b.is_err());
        assert_connect_error(call.await.unwrap().unwrap_err());
    })
    .await
    .expect("all peers rejected TLS but call did not finish");
}

#[tokio::test]
async fn eager_endpoint_connect_preserves_error_visibility() {
    let peer = listener().await;
    let ep = endpoint(&peer);
    timeout(WAIT, async {
        let reject = async {
            hello(&peer)
                .await
                .into_stream(rejecting_server_config())
                .await
        };
        let (client, server) = tokio::join!(ep.connect(), reject);
        assert!(server.is_err());
        assert_connect_error(client.unwrap_err());
    })
    .await
    .expect("eager TLS connect timed out");

    // Allow for Winsock retries before a closed loopback port reports refusal.
    let addr = peer.local_addr().unwrap();
    drop(peer);
    let ep = Endpoint::from_shared(format!("http://{addr}")).unwrap();
    assert_connect_error(
        timeout(Duration::from_secs(10), ep.connect())
            .await
            .unwrap()
            .unwrap_err(),
    );
}
