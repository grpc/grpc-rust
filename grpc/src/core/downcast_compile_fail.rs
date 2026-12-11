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

//! Doctests asserting soundness invariants of [`DowncastSlot`](super::DowncastSlot)
//! and message downcasting.  Only built when running doctests.
//!
//! These tests guard two things:
//! - `DowncastSlot<'s, 'b>` is invariant in `'b`.  That invariance is implicit
//!   (it comes from `&mut dyn ErasedSlot<'b>`), so a refactor could silently
//!   lose it without any ordinary test failing.
//! - Message implementations cannot shorten the lifetime of an invariant or
//!   mutably-borrowed stored view when filling a slot.
//!
//! A `compile_fail` test passes on *any* compile error, so each one differs
//! minimally from a counterpart in this baseline, which must compile.  (Error
//! codes are deliberately not pinned: rustdoc only checks them on nightly, and
//! the exact error may change between compiler versions.)
//!
//! ```
//! use std::sync::Mutex;
//! use bytes::Buf;
//! use grpc::core::{DowncastSlot, MessageType, RecvMessage, SendMessage};
//!
//! // Counterpart of `_covariant_slot` and `_contravariant_slot`: passing a
//! // `DowncastSlot` through with the same `'b` compiles.
//! fn same_lifetime<'s, 'b>(slot: DowncastSlot<'s, 'b>) -> DowncastSlot<'s, 'b> {
//!     slot
//! }
//!
//! struct StringMut<'a>(&'a mut String);
//! struct StringMutType;
//! impl MessageType for StringMutType {
//!     type Target<'a> = StringMut<'a>;
//! }
//!
//! // Counterpart of `_mut_ref_to_stored_view`: a message that stores a view
//! // can offer a freshly reborrowed view of the same data.
//! struct StoredViewMsg<'a>(StringMut<'a>);
//! impl RecvMessage for StoredViewMsg<'_> {
//!     fn decode(&mut self, _: &mut dyn Buf) -> Result<(), String> {
//!         Ok(())
//!     }
//!     fn downcast_into<'b>(&'b mut self, slot: DowncastSlot<'_, 'b>) {
//!         slot.fill::<StringMutType>(StringMut(&mut *self.0.0));
//!     }
//! }
//!
//! // Counterpart of `_invariant_view`: an invariant view is fine when its
//! // lifetime does not need to be shortened.
//! struct MutexType;
//! impl MessageType for MutexType {
//!     type Target<'a> = &'a Mutex<String>;
//! }
//! struct MutexMsg(Mutex<String>);
//! impl SendMessage for MutexMsg {
//!     fn encode(&self) -> Result<Box<dyn Buf + Send + Sync>, String> {
//!         unimplemented!()
//!     }
//!     fn downcast_into<'b>(&'b self, slot: DowncastSlot<'_, 'b>) {
//!         slot.fill::<MutexType>(&self.0);
//!     }
//! }
//!
//! let mut s = String::from("x");
//! let mut m = StoredViewMsg(StringMut(&mut s));
//! let d: &mut dyn RecvMessage = &mut m;
//! d.downcast_mut::<StringMutType>().unwrap().0.push('y');
//! assert_eq!(s, "xy");
//!
//! let m = MutexMsg(Mutex::new(String::from("x")));
//! let d: &dyn SendMessage = &m;
//! assert_eq!(*d.downcast_ref::<MutexType>().unwrap().lock().unwrap(), "x");
//! ```

/// An implementation cannot hand out a mutable reference to its stored view
/// (`&'b mut StringMut<'a>`) as a shorter-lived `&'b mut StringMut<'b>`;
/// otherwise callers could store a short-lived view into the long-lived
/// message.  Compare `StoredViewMsg` in the baseline.
///
/// ```compile_fail
/// use bytes::Buf;
/// use grpc::core::{DowncastSlot, MessageType, RecvMessage};
///
/// struct StringMut<'a>(&'a mut String);
/// struct SlotRefType;
/// impl MessageType for SlotRefType {
///     type Target<'a> = &'a mut StringMut<'a>;
/// }
///
/// struct StoredViewMsg<'a>(StringMut<'a>);
/// impl RecvMessage for StoredViewMsg<'_> {
///     fn decode(&mut self, _: &mut dyn Buf) -> Result<(), String> {
///         unimplemented!()
///     }
///     fn downcast_into<'b>(&'b mut self, slot: DowncastSlot<'_, 'b>) {
///         slot.fill::<SlotRefType>(&mut self.0);
///     }
/// }
/// ```
fn _mut_ref_to_stored_view() {}

/// An implementation cannot shorten the lifetime of an invariant view, since
/// callers could then store short-lived data in it.  Compare `MutexMsg` in the
/// baseline.
///
/// ```compile_fail
/// use std::sync::Mutex;
/// use bytes::Buf;
/// use grpc::core::{DowncastSlot, MessageType, SendMessage};
///
/// struct MutexType;
/// impl MessageType for MutexType {
///     type Target<'a> = &'a Mutex<&'a str>;
/// }
/// struct MutexMsg<'a>(Mutex<&'a str>);
/// impl SendMessage for MutexMsg<'_> {
///     fn encode(&self) -> Result<Box<dyn Buf + Send + Sync>, String> {
///         unimplemented!()
///     }
///     fn downcast_into<'b>(&'b self, slot: DowncastSlot<'_, 'b>) {
///         slot.fill::<MutexType>(&self.0);
///     }
/// }
/// ```
fn _invariant_view() {}

/// `DowncastSlot<'s, 'b>` must not be covariant in `'b`: shortening `'b` would
/// let `downcast_into` fill a long-lived slot with a view borrowing a stack
/// local, producing a dangling reference in the caller.  Compare
/// `same_lifetime` in the baseline.
///
/// ```compile_fail
/// use grpc::core::DowncastSlot;
///
/// fn coerce_covariant<'s, 'long: 'short, 'short>(
///     slot: DowncastSlot<'s, 'long>,
/// ) -> DowncastSlot<'s, 'short> {
///     slot
/// }
/// ```
fn _covariant_slot() {}

/// `DowncastSlot<'s, 'b>` must not be contravariant in `'b`: lengthening `'b`
/// would let `downcast_into` fill a short-lived slot with a contravariant
/// `Target<'static>` (e.g. `fn(&'static str)`), which the caller would receive
/// as `Target<'b>` and could call with a non-`'static` borrow.  Compare
/// `same_lifetime` in the baseline.
///
/// ```compile_fail
/// use grpc::core::DowncastSlot;
///
/// fn coerce_contravariant<'s, 'long: 'short, 'short>(
///     slot: DowncastSlot<'s, 'short>,
/// ) -> DowncastSlot<'s, 'long> {
///     slot
/// }
/// ```
fn _contravariant_slot() {}
