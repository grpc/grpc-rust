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

//! A helloworld client with an interceptor that modifies messages.
//!
//! The interceptor appends `[client-req]` to the name in each outgoing
//! `HelloRequest`, and appends `[client-resp]` to each incoming `HelloReply`
//! before the application sees it.
//!
//! Run `cargo run --bin grpc-interceptors-server` first, then
//! `cargo run --bin grpc-interceptors-client [name]`.

#[allow(unused, clippy::all)]
mod generated {
    pub mod helloworld {
        grpc::include_generated_proto!("generated/helloworld", "helloworld");
    }
}

use std::env;
use std::sync::Arc;

use generated::helloworld::HelloReply;
use generated::helloworld::HelloRequest;
use generated::helloworld::greeter_client::GreeterClient;
use grpc::client::CallOptions;
use grpc::client::Channel;
use grpc::client::InvokeOnce;
use grpc::client::RecvStream;
use grpc::client::RequestHeaders;
use grpc::client::ResponseStreamItem;
use grpc::client::SendOptions;
use grpc::client::SendStream;
use grpc::client::interceptor::Intercept;
use grpc::client::interceptor::InvokeExt;
use grpc::core::RecvMessage;
use grpc::core::SendMessage;
use grpc::core::StreamEnded;
use grpc::credentials::LocalChannelCredentials;
use grpc_protobuf::ProtoMut;
use grpc_protobuf::ProtoSendMessage;
use grpc_protobuf::ProtoView;
use protobuf::proto;

/// A client interceptor that wraps each call's streams so it can modify the
/// messages flowing through them.
#[derive(Clone)]
struct TaggingInterceptor;

impl<I: InvokeOnce> Intercept<I> for TaggingInterceptor {
    type SendStream = TaggingSendStream<I::SendStream>;
    type RecvStream = TaggingRecvStream<I::RecvStream>;

    async fn intercept(
        &self,
        headers: RequestHeaders,
        options: CallOptions,
        next: I,
    ) -> (Self::SendStream, Self::RecvStream) {
        let (tx, rx) = next.invoke_once(headers, options).await;
        (
            TaggingSendStream { inner: tx },
            TaggingRecvStream { inner: rx },
        )
    }
}

/// Wraps the request stream and modifies each request before it is sent.
struct TaggingSendStream<S> {
    inner: S,
}

impl<S: SendStream> SendStream for TaggingSendStream<S> {
    async fn send(
        &mut self,
        msg: &dyn SendMessage,
        options: SendOptions,
    ) -> Result<(), StreamEnded> {
        // Outgoing messages are borrowed immutably, so to change one we copy
        // it (preserving all of its fields), modify the copy, and send that
        // instead.
        if let Some(request) = msg.downcast_ref::<ProtoView<HelloRequest>>() {
            let mut modified = request.to_owned();
            modified.set_name(format!("{} [client-req]", request.name()));
            return self
                .inner
                .send(&ProtoSendMessage::from_view(&modified), options)
                .await;
        }
        self.inner.send(msg, options).await
    }
}

/// Wraps the response stream and modifies each response after it is received.
struct TaggingRecvStream<R> {
    inner: R,
}

impl<R: RecvStream> RecvStream for TaggingRecvStream<R> {
    async fn recv(&mut self, msg: &mut dyn RecvMessage) -> ResponseStreamItem {
        let item = self.inner.recv(msg).await;
        if let ResponseStreamItem::Message = item {
            // `msg` now contains the decoded response.  Received messages are
            // decoded in place, so we can edit them via a mutable view.
            if let Some(mut reply) = msg.downcast_mut::<ProtoMut<HelloReply>>() {
                let message = format!("{} [client-resp]", reply.message());
                reply.set_message(message);
            }
        }
        item
    }
}

#[tokio::main]
async fn main() {
    let name = env::args()
        .nth(1)
        .unwrap_or_else(|| "Rust World".to_owned());

    let channel = Channel::builder(
        "dns:///[::1]:50051",
        Arc::new(LocalChannelCredentials::new()),
        grpc_tokio::runtime(),
    )
    .build();

    // Attach the interceptor to the channel.  The generated client accepts
    // anything that implements `Invoke`, including intercepted channels.
    let client = GreeterClient::new(channel.with_interceptor(TaggingInterceptor));

    println!("Sending name: {name:?}");
    let request = proto!(HelloRequest { name });
    let response = client
        .say_hello(request.as_view())
        .await
        .expect("RPC error");

    println!("Greeting: {:?}", response.message().to_string());
}
