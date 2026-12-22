/*
 *
 * Copyright 2025 gRPC authors.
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

//! The official Rust implementation of [gRPC], a high performance, open source,
//! universal RPC framework.
//!
//! > NOTE: This version is a preview and not recommended for any production
//! > use.  All APIs are unstable.  Proceed at your own risk.
//!
//! # Documentation, Examples, and Getting Started
//!
//! Please see [our website] for everything you should need to get started using
//! gRPC.
//!
//! # Runtimes
//!
//! This crate is runtime-agnostic: all I/O, timers, and task spawning are
//! performed through a pluggable runtime that must be provided when creating
//! a channel or server listener. Tokio support is provided by the `grpc-tokio`
//! crate.
//!
//! # Feature Flags
//!
//! There are currently no supported feature flags.
//!
//! # Modules
//!
//! * [`client`] - Creating and working with gRPC client-side channels
//! * [`credentials`] - Securing connections and providing access tokens
//! * [`metadata`] - Data sent with all RPCs typically used by interceptors
//! * [`core`] - Common types shared between clients and servers
//! * [`attributes`] - Generic key/value storage used by gRPC plugins
//! * [`rt`] - The runtime used for I/O, timers, and background tasks
//!
//! [gRPC]: https://grpc.io
//! [our website]: https://grpc.io/docs/languages/rust
#![allow(dead_code, unused_variables)]

pub mod attributes;
pub mod client;
pub(crate) mod codec;
pub mod core;
pub mod credentials;
pub mod metadata;
pub mod rt;
pub mod server;

mod backoff;
mod inmemory;
mod macros;
mod send_future;
mod status;

pub use status::Result;
pub use status::StatusCodeError;
pub use status::StatusError;
/// A re-export of [`async-trait`](https://docs.rs/async-trait) for use with
/// codegen.
pub use tonic::async_trait;

#[cfg(feature = "__unstable")]
#[doc(hidden)]
pub mod __unstable {
    pub use crate::private::UnstableToken;
    pub use crate::private::UnstableTrait;

    pub mod rt {
        pub use crate::rt::unstable::*;

        /// Establishes a TCP connection using the given runtime.
        pub fn grpc_runtime_tcp_stream(
            runtime: &crate::rt::GrpcRuntime,
            target: std::net::SocketAddr,
            opts: TcpOptions,
        ) -> BoxFuture<Result<Box<dyn GrpcEndpoint>, String>> {
            runtime.tcp_stream(target, opts)
        }

        /// Establishes a Unix domain socket connection using the given runtime.
        pub fn grpc_runtime_unix_stream(
            runtime: &crate::rt::GrpcRuntime,
            path: std::path::PathBuf,
            opts: UnixSocketOptions,
        ) -> BoxFuture<Result<Box<dyn GrpcEndpoint>, String>> {
            runtime.unix_stream(path, opts)
        }
    }
    pub mod client {
        pub mod boxed {
            pub use crate::client::boxed::*;
        }
        pub mod load_balancing {
            pub use crate::client::load_balancing::*;
        }
        pub mod name_resolution {
            pub use crate::client::name_resolution::*;
        }
        pub mod service_config {
            pub use crate::client::service_config::*;
        }
        pub mod transport {
            pub use crate::client::transport::*;
        }
    }
    pub mod credentials {
        pub mod client {
            pub use crate::credentials::client::*;
        }
        pub mod server {
            pub use crate::credentials::server::*;
        }
        pub mod common {
            pub use crate::credentials::common::*;
        }

        pub const fn protocol_info_new(
            security_protocol: &'static str,
        ) -> crate::credentials::ProtocolInfo {
            crate::credentials::ProtocolInfo::new(security_protocol)
        }
    }
    pub mod metadata {
        /// Converts an HTTP [`http::HeaderMap`] into a [`crate::metadata::MetadataMap`].
        pub fn metadata_map_from_headers(
            headers: &http::HeaderMap,
        ) -> Result<crate::metadata::MetadataMap, String> {
            crate::metadata::MetadataMap::from_headers(headers)
        }

        /// Converts a [`crate::metadata::MetadataMap`] into an HTTP [`http::HeaderMap`].
        pub fn metadata_map_into_headers(map: crate::metadata::MetadataMap) -> http::HeaderMap {
            map.into_headers()
        }
    }
}

#[cfg(feature = "__internal")]
#[doc(hidden)]
pub mod __internal {
    pub use crate::private::InternalToken;
    pub use crate::private::InternalTrait;

    pub mod backoff {
        pub use crate::backoff::*;
    }
    pub mod client {
        pub mod name_resolution {
            pub mod config_selector {
                pub use crate::client::name_resolution::config_selector::*;
            }
        }
        pub mod load_balancing {
            /// Subchannel producers: data published by a subchannel to the
            /// LB policies that watch it.
            pub mod producer {
                pub use crate::client::load_balancing::producer::*;
            }
        }
        pub mod service_config {
            pub use crate::client::service_config::duration::GrpcDuration;
            pub use crate::client::service_config::serde_bindings::SerdeI64;
        }
    }
}

/// These private types are only intended to be used in exported traits, where
/// the trait must be exposed for direct use, but we need to put some
/// restrictions on the trait. Prefer to use 'pub use' in __unstable or
/// __internal instead of using this.
///
/// For functions and struct methods, instead of using this, forwarding
/// functions are added to __unstable or __internal.
///
/// For structs and enums, instead of using this, 'pub use' is added to
/// __unstable or __internal.
mod private {
    /// A zero-sized type used on an exported trait so only the grpc crate can
    /// call or implement methods with this argument. These methods may be
    /// modified or deleted. The type is private to this crate.
    pub struct SealedToken;
    /// A trait used as a supertrait of an exported trait so only the grpc crate
    /// can implement the trait and methods may be added. The type is private
    /// to this crate. The traits are unrestricted for consumers.
    ///
    /// This trait does not imply that methods may be modified or deleted.
    /// [`SealedToken`] must be used in addition to this trait to denote sealed
    /// methods.
    pub trait SealedTrait {}

    /// A zero-sized type used on an exported trait where only grpc-authored
    /// crates should call or implement methods with this argument. These
    /// methods may be modified or deleted.
    pub struct InternalToken;
    /// A trait used as a supertrait of an exported trait where only
    /// grpc-authored crates should implement the trait and methods may be
    /// added. The traits are unrestricted for consumers.
    ///
    /// This trait does not imply that methods may be modified or deleted.
    /// [`InternalToken`] must be used in addition to this trait to denote
    /// internal methods.
    pub trait InternalTrait {}

    /// A zero-sized type used on an exported trait for methods which may be
    /// modified or deleted. Unstable methods are generally not safe to use from
    /// libraries since libraries should not require a specific version of the
    /// grpc crate.
    pub struct UnstableToken;
    /// A trait used as a supertrait of an exported trait where methods may be
    /// added. The traits are unrestricted for consumers. Unstable traits are
    /// generally not safe to implement from libraries since libraries should
    /// not require a specific version of the grpc crate.
    ///
    /// This trait does not imply that methods may be modified or deleted.
    /// [`UnstableToken`] must be used in addition to this trait to denote
    /// unstable methods.
    pub trait UnstableTrait {}
}

#[cfg(test)]
mod echo_pb {
    include!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/src/generated/grpc_examples_echo.rs"
    ));
}

#[cfg(test)]
mod stub_server;
