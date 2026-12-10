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

//! gRPC [`ChannelCredentials`](grpc::credentials::ChannelCredentials) and
//! [`ServerCredentials`](grpc::credentials::ServerCredentials) implemented
//! using [ALTS] (Application Layer Transport Security).
//!
//! ALTS is a mutual authentication and transport encryption system developed
//! by Google and used to secure RPC communications within Google's
//! infrastructure. It is available to applications running on Google Cloud
//! Platform. The handshake is performed by the ALTS handshaker service,
//! provided by the metadata server, which authenticates the workloads using
//! their service accounts.
//!
//! > NOTE: This version is a preview and not recommended for any production
//! > use.  All APIs are unstable.  Proceed at your own risk.
//!
//! [ALTS]: https://cloud.google.com/docs/security/encryption-in-transit/application-layer-transport-security

mod context;
#[allow(dead_code)]
mod crypt;
#[allow(dead_code)]
mod handshaker;
mod proto;
#[allow(dead_code)]
mod record;

#[cfg(test)]
mod test;

pub use context::AltsContext;
pub use context::client_authorization_check;
