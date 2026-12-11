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

//! A helloworld server with an interceptor that modifies messages.
//!
//! The interceptor appends `[server-req]` to the name in each incoming
//! `HelloRequest` before the handler sees it, and appends `[server-resp]` to
//! each outgoing `HelloReply` after the handler produces it.
//!
//! Run with `cargo run --bin grpc-interceptors-server`, then run
//! `cargo run --bin grpc-interceptors-client` in another terminal.

#[allow(unused, clippy::all)]
mod generated {
    pub mod helloworld {
        grpc::include_generated_proto!("generated/helloworld", "helloworld");
    }
}

use std::net::TcpListener;
use std::sync::Arc;

use generated::helloworld::HelloReply;
use generated::helloworld::HelloReplyMut;
use generated::helloworld::HelloRequest;
use generated::helloworld::HelloRequestView;
use generated::helloworld::greeter_server::Greeter;
use generated::helloworld::greeter_server::GreeterServer;
use grpc::core::RecvMessage;
use grpc::core::StreamEnded;
use grpc::core::StreamError;
use grpc::credentials::LocalServerCredentials;
use grpc::server::CallOptions;
use grpc::server::Handle;
use grpc::server::Http2Listener;
use grpc::server::RecvStream;
use grpc::server::RequestHeaders;
use grpc::server::ResponseStreamItem;
use grpc::server::SendOptions;
use grpc::server::SendStream;
use grpc::server::Server;
use grpc::server::Trailers;
use grpc::server::interceptor::Intercept;
use grpc_protobuf::ProtoMut;
use grpc_protobuf::ProtoSendMessage;
use grpc_protobuf::ProtoView;
use grpc_protobuf::ServerStatus;

/// The service implementation.  It knows nothing about the interceptor.
struct MyGreeter;

#[grpc::async_trait]
impl Greeter for MyGreeter {
    async fn say_hello(
        &self,
        request: HelloRequestView<'_>,
        mut response: HelloReplyMut<'_>,
    ) -> ServerStatus {
        println!("Handler received name: {:?}", request.name().to_string());
        response.set_message(format!("Hello {}!", request.name()));
        Ok(())
    }
}

/// A server interceptor that wraps each call's streams so it can modify the
/// messages flowing through them.
#[derive(Clone)]
struct TaggingInterceptor;

impl Intercept for TaggingInterceptor {
    async fn intercept(
        &self,
        headers: RequestHeaders,
        options: CallOptions,
        tx: &mut impl SendStream,
        rx: impl RecvStream + 'static,
        next: &impl Handle,
    ) -> Trailers {
        let mut tx = TaggingSendStream { inner: tx };
        let rx = TaggingRecvStream { inner: rx };
        next.handle(headers, options, &mut tx, rx).await
    }
}

/// Wraps the request stream and modifies each request after it is received.
struct TaggingRecvStream<R> {
    inner: R,
}

impl<R: RecvStream> RecvStream for TaggingRecvStream<R> {
    async fn next(&mut self, msg: &mut dyn RecvMessage) -> Option<Result<(), StreamError>> {
        let result = self.inner.next(msg).await;
        if let Some(Ok(())) = result {
            // `msg` now contains the decoded request.  Received messages are
            // decoded in place, so we can edit them via a mutable view.
            if let Some(mut request) = msg.downcast_mut::<ProtoMut<HelloRequest>>() {
                let name = format!("{} [server-req]", request.name());
                request.set_name(name);
            }
        }
        result
    }
}

/// Wraps the response stream and modifies each response before it is sent.
struct TaggingSendStream<'a, S> {
    inner: &'a mut S,
}

impl<S: SendStream> SendStream for TaggingSendStream<'_, S> {
    async fn send(
        &mut self,
        item: ResponseStreamItem<'_>,
        options: SendOptions,
    ) -> Result<(), StreamEnded> {
        if let ResponseStreamItem::Message(msg) = &item {
            // Outgoing messages are borrowed immutably, so to change one we
            // copy it (preserving all of its fields), modify the copy, and send
            // that instead.
            if let Some(reply) = msg.downcast_ref::<ProtoView<HelloReply>>() {
                let mut modified = reply.to_owned();
                modified.set_message(format!("{} [server-resp]", reply.message()));
                let modified = ProtoSendMessage::from_view(&modified);
                return self
                    .inner
                    .send(ResponseStreamItem::Message(&modified), options)
                    .await;
            }
        }
        self.inner.send(item, options).await
    }
}

#[tokio::main]
async fn main() {
    let addr = "[::1]:50051";

    let server = Server::builder()
        .interceptor(TaggingInterceptor)
        .add_service(GreeterServer::new(MyGreeter))
        .build();

    let socket = TcpListener::bind(addr).expect("failed to bind TCP socket");
    let listener = Http2Listener::tcp(
        socket,
        Arc::new(LocalServerCredentials::new()),
        grpc_tokio::runtime(),
    )
    .expect("failed to create listener")
    .build();

    println!("GreeterServer listening on {addr}");
    server.serve(listener).await.expect("server failed");
}
