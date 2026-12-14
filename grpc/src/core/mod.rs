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

//! Core gRPC types common to clients and servers.
//!
//! This module provides the fundamental types used in gRPC communication, such
//! as message traits.
//!
//! Most applications should not need to use these types directly, as they are
//! typically used by generated code.  However, they may be necessary when
//! implementing custom interceptors or advanced features.
//!
//! # Key Concepts
//!
//! - **[`SendMessage`] / [`RecvMessage`]:** Traits for encoding and decoding
//!   messages.
//! - **[`StreamEnded`]:** Returned when sending on a stream that has ended.
//! - **[`StreamError`]:** Returned when receiving on a server stream that
//!   terminated early.

use std::any::TypeId;
use std::fmt::Display;
use std::fmt::Formatter;
use std::fmt::Result as FmtResult;
use std::hash::Hash;

use bytes::Buf;

use crate::attributes::Attributes;
use crate::byte_str::ByteStr;
use crate::credentials::SecurityInfo;

/// Represents a message sent by either a client or a server.
pub trait SendMessage: Send + Sync {
    /// Encodes the message (`self`) as binary data.
    fn encode(&self) -> Result<Box<dyn Buf + Send + Sync>, String>;

    /// Not intended to be called directly; call `downcast` on a `&dyn
    /// SendMessage` instead.  Codecs implement this to make their messages
    /// downcastable.
    ///
    /// Implementations call [`slot.fill::<T>(view)`](DowncastSlot::fill) with
    /// the [`ViewKind`] `T` they support, where `view` is borrowed from
    /// `self`.  The default implementation does nothing, meaning the message
    /// cannot be downcast.
    fn downcast_into<'b>(&'b self, slot: DowncastSlot<'_, 'b>) {
        let _ = slot;
    }
}

/// Represents a message received by either a client or a server.
pub trait RecvMessage: Send + Sync {
    /// Decodes `data` into `self`.
    fn decode(&mut self, data: &mut dyn Buf) -> Result<(), String>;

    /// Not intended to be called directly; call `downcast` on a `&mut dyn
    /// RecvMessage` instead.  Codecs implement this to make their messages
    /// downcastable.
    ///
    /// Implementations call [`slot.fill::<T>(view)`](DowncastSlot::fill) with
    /// the [`ViewKind`] `T` they support, where `view` is mutably borrowed
    /// from `self`.  The default implementation does nothing, meaning the
    /// message cannot be downcast.
    fn downcast_into<'b>(&'b mut self, slot: DowncastSlot<'_, 'b>) {
        let _ = slot;
    }
}

/// The error returned by stream send operations when the stream has ended.
///
/// This error carries no details.  On the client, the RPC's final status, which
/// explains why the stream ended, is reported separately on the
/// [`RecvStream`](crate::client::RecvStream).  On the server, the stream may
/// have been cancelled by the client, reached its deadline, or encountered an
/// I/O error.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct StreamEnded;

impl Display for StreamEnded {
    fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
        f.write_str("stream ended")
    }
}

impl std::error::Error for StreamEnded {}

/// The error returned by server stream receive operations when the RPC
/// terminated before the client closed its sending side of the stream.
///
/// This error carries no details.  Scenarios that could result in this error
/// include: the client cancelled the RPC, the deadline expired, an I/O error
/// occurred, or the server handler sent the trailers.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct StreamError;

impl Display for StreamError {
    fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
        f.write_str("stream terminated before client finished sending")
    }
}

impl std::error::Error for StreamError {}

/// Names a kind of message view that a [`SendMessage`] or [`RecvMessage`] can
/// be downcast to, e.g. by interceptors.
///
/// The implementing type is a `'static` marker that is never instantiated; it
/// only identifies the view type.  The view itself, [`View`](Self::View),
/// may borrow from the message, so it is parameterized by a lifetime.  For
/// example, a marker for protobuf message `M` might use `M::View<'a>` as its
/// `View<'a>`.
///
/// Markers are compared by their own [`TypeId`], so only the crate that
/// defines a marker can decide what it downcasts to.
pub trait ViewKind: 'static {
    /// The view type produced by downcasting, borrowed for `'a`.
    type View<'a>;
}

/// A destination for a downcast view, passed to [`SendMessage::downcast_into`]
/// and [`RecvMessage::downcast_into`].
///
/// The slot was created for exactly one [`ViewKind`] chosen by the caller.
/// Implementations provide views via [`fill`](Self::fill); non-matching
/// `ViewKind`s are ignored.
///
/// `'b` is the lifetime of the borrow of the message being downcast; views
/// passed to `fill` must be valid for at least that long.  `'s` is the lifetime
/// of the slot itself.
pub struct DowncastSlot<'s, 'b>(&'s mut dyn ErasedSlot<'b>);

/// The storage behind a [`DowncastSlot`] for marker type `T`.
struct TaggedSlot<'b, T: ViewKind>(Option<T::View<'b>>);

/// Erases `T` from a [`TaggedSlot`] so that [`DowncastSlot`] (and therefore
/// `downcast_into`) need not be generic.  Trait objects are invariant in their
/// lifetime parameters, so `'b` cannot change after erasure.
///
/// This trait is private and `TaggedSlot` is its only implementation, which
/// `DowncastSlot::fill` relies on for soundness.
trait ErasedSlot<'b> {
    /// Returns the `TypeId` of the marker type `T` of the `TaggedSlot`.
    fn marker_type_id(&self) -> TypeId;
}

impl<'b, T: ViewKind> ErasedSlot<'b> for TaggedSlot<'b, T> {
    fn marker_type_id(&self) -> TypeId {
        TypeId::of::<T>()
    }
}

impl<'b> DowncastSlot<'_, 'b> {
    /// Returns true if this slot is requesting a view of type `T`.
    //
    // Not public for now; it would only be needed to allow multiple view types
    // from one message, since a mutable view borrows `self` for `'b` and so
    // only one can be constructed.  Making it public later is non-breaking.
    fn is<T: ViewKind>(&self) -> bool {
        self.0.marker_type_id() == TypeId::of::<T>()
    }

    /// Provides `view` as the result of the downcast if this slot is
    /// requesting a view of type `T`; otherwise does nothing.
    pub fn fill<T: ViewKind>(self, view: T::View<'b>) {
        if self.is::<T>() {
            let erased: *mut dyn ErasedSlot<'b> = self.0;
            // SAFETY: `ErasedSlot` is private and only implemented by
            // `TaggedSlot<'b, U>`, whose `marker_type_id` is
            // `TypeId::of::<U>()`.  `is::<T>()` passed, so `U == T`, and
            // `DowncastSlot` is invariant in `'b`, so the pointee is a
            // `TaggedSlot<'b, T>`.
            let slot = unsafe { &mut *(erased as *mut TaggedSlot<'b, T>) };
            slot.0 = Some(view);
        }
    }
}

impl std::fmt::Debug for DowncastSlot<'_, '_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
        f.debug_struct("DowncastSlot").finish_non_exhaustive()
    }
}

impl dyn SendMessage + '_ {
    /// Returns a view of this message as `T::View`, if it supports `T`.
    pub fn downcast<T: ViewKind>(&self) -> Option<T::View<'_>> {
        let mut slot = TaggedSlot::<T>(None);
        self.downcast_into(DowncastSlot(&mut slot));
        slot.0
    }
}

impl dyn RecvMessage + '_ {
    /// Returns a view of this message as `T::View`, if it supports `T`.
    ///
    /// The message is mutably borrowed for as long as the view lives, so `T`
    /// may provide a mutable view (for example, a protobuf `Mut`).
    pub fn downcast<T: ViewKind>(&mut self) -> Option<T::View<'_>> {
        let mut slot = TaggedSlot::<T>(None);
        self.downcast_into(DowncastSlot(&mut slot));
        slot.0
    }
}

#[cfg(test)]
mod downcast_tests;

#[cfg(doctest)]
mod downcast_compile_fail;

/// An Address is an identifier that indicates how to connect to a server.
#[non_exhaustive]
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Address {
    /// The network type is used to identify what kind of transport to create
    /// when connecting to this address.  Typically TCP_IP_ADDRESS_TYPE.
    pub network_type: &'static str,

    /// The address itself is passed to the transport in order to create a
    /// connection to it.
    pub address: ByteStr,

    /// Attributes contains arbitrary data about this address intended for
    /// consumption by the subchannel.
    pub attributes: Attributes,
}

impl Hash for Address {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.network_type.hash(state);
        self.address.hash(state);
    }
}

impl Display for Address {
    #[allow(clippy::to_string_in_format_args)]
    fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
        write!(f, "{}:{}", self.network_type, self.address.to_string())
    }
}

/// Information about the connection to the RPC's peer (from the client/server
/// pair).
#[derive(Debug, Clone)]
pub struct ConnectionInfo {
    local_address: Address,
    remote_address: Address,
    security_info: SecurityInfo,
}

impl ConnectionInfo {
    /// Constructs a new instance with the given fields.
    pub fn new(
        local_address: Address,
        remote_address: Address,
        security_info: SecurityInfo,
    ) -> Self {
        Self {
            local_address,
            remote_address,
            security_info,
        }
    }

    /// Returns the connection's local address.
    pub fn local_address(&self) -> &Address {
        &self.local_address
    }

    /// Returns the peer's address.
    pub fn remote_address(&self) -> &Address {
        &self.remote_address
    }

    /// Returns the connection's security information (e.g. TLS parameters).
    pub fn security_info(&self) -> &SecurityInfo {
        &self.security_info
    }
}

#[cfg(test)]
pub(crate) fn test_connection_info() -> ConnectionInfo {
    ConnectionInfo {
        local_address: Address {
            network_type: "",
            address: ByteStr::default(),
            attributes: Attributes::new(),
        },
        remote_address: Address {
            network_type: "",
            address: ByteStr::default(),
            attributes: Attributes::new(),
        },
        security_info: SecurityInfo::new(""),
    }
}
