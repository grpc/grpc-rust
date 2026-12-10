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

//! Tests for `downcast_ref` on `dyn SendMessage` and `downcast_mut` on
//! `dyn RecvMessage`.  See also `downcast_compile_fail.rs` for misuses that
//! must not compile.

use bytes::Buf;
use bytes::Bytes;

use super::DowncastSlot;
use super::MessageType;
use super::RecvMessage;
use super::SendMessage;

/// A view of a `String`, standing in for e.g. a protobuf message view.
struct StrView<'a>(&'a str);
/// A mutable view of a `String`.
struct StringMut<'a>(&'a mut String);

impl StringMut<'_> {
    fn push(&mut self, s: &str) {
        self.0.push_str(s);
    }
}

/// Marker for downcasting to `StrView`.
struct StrViewType;
impl MessageType for StrViewType {
    type Target<'a> = StrView<'a>;
}

/// Marker for downcasting to `StringMut`.
struct StringMutType;
impl MessageType for StringMutType {
    type Target<'a> = StringMut<'a>;
}

/// A marker with the same `Target` as `StrViewType`, but which no message
/// supports.
struct OtherStrViewType;
impl MessageType for OtherStrViewType {
    type Target<'a> = StrView<'a>;
}

/// A marker that tries to extend the view's lifetime to `'static`.
struct StaticStrViewType;
impl MessageType for StaticStrViewType {
    type Target<'a> = StrView<'static>;
}

/// A message that borrows its contents, like the protobuf send message.
struct SendMsg<'a>(&'a String);

impl SendMessage for SendMsg<'_> {
    fn encode(&self) -> Result<Box<dyn Buf + Send + Sync>, String> {
        Ok(Box::new(Bytes::from(self.0.clone())))
    }

    fn downcast_into<'b>(&'b self, slot: DowncastSlot<'_, 'b>) {
        slot.fill::<StrViewType>(StrView(self.0));
    }
}

/// A message that mutably borrows its contents, like the protobuf receive
/// message.
struct RecvMsg<'a>(&'a mut String);

impl RecvMessage for RecvMsg<'_> {
    fn decode(&mut self, data: &mut dyn Buf) -> Result<(), String> {
        let bytes = data.copy_to_bytes(data.remaining());
        *self.0 = String::from_utf8(bytes.to_vec()).map_err(|e| e.to_string())?;
        Ok(())
    }

    fn downcast_into<'b>(&'b mut self, slot: DowncastSlot<'_, 'b>) {
        slot.fill::<StringMutType>(StringMut(self.0));
    }
}

/// A message that uses the default `downcast_into`.
struct OpaqueMsg;

impl SendMessage for OpaqueMsg {
    fn encode(&self) -> Result<Box<dyn Buf + Send + Sync>, String> {
        Ok(Box::new(Bytes::new()))
    }
}

impl RecvMessage for OpaqueMsg {
    fn decode(&mut self, _data: &mut dyn Buf) -> Result<(), String> {
        Ok(())
    }
}

/// A message that wraps another and forwards downcasts to it.
struct Wrapper<M>(M);

impl<M: RecvMessage> RecvMessage for Wrapper<M> {
    fn decode(&mut self, data: &mut dyn Buf) -> Result<(), String> {
        self.0.decode(data)
    }

    fn downcast_into<'b>(&'b mut self, slot: DowncastSlot<'_, 'b>) {
        self.0.downcast_into(slot);
    }
}

#[test]
fn downcast_ref_matching_type() {
    let s = String::from("hello");
    let msg = SendMsg(&s);
    let msg: &dyn SendMessage = &msg;
    let view = msg.downcast_ref::<StrViewType>().unwrap();
    assert_eq!(view.0, "hello");
}

#[test]
fn downcast_ref_other_type_with_same_target_is_none() {
    let s = String::from("hello");
    let msg = SendMsg(&s);
    let msg: &dyn SendMessage = &msg;
    assert!(msg.downcast_ref::<OtherStrViewType>().is_none());
    assert!(msg.downcast_ref::<StringMutType>().is_none());
}

// Markers are matched by their own `TypeId`, so a marker with
// `Target<'a> = StrView<'static>` cannot forge a `'static` borrow.
#[test]
fn downcast_ref_cannot_extend_lifetime() {
    let s = String::from("hello");
    let msg = SendMsg(&s);
    let msg: &dyn SendMessage = &msg;
    assert!(msg.downcast_ref::<StaticStrViewType>().is_none());
}

#[test]
fn downcast_ref_default_impl_is_none() {
    let msg: &dyn SendMessage = &OpaqueMsg;
    assert!(msg.downcast_ref::<StrViewType>().is_none());
}

#[test]
fn downcast_mut_modifies_message() {
    let mut s = String::from("hello");
    let mut msg = RecvMsg(&mut s);
    {
        let msg: &mut dyn RecvMessage = &mut msg;
        msg.downcast_mut::<StringMutType>().unwrap().push(", world");
        msg.downcast_mut::<StringMutType>().unwrap().push("!");
    }
    assert_eq!(*msg.0, "hello, world!");
    assert_eq!(s, "hello, world!");
}

#[test]
fn downcast_mut_after_decode() {
    let mut s = String::new();
    let mut msg = RecvMsg(&mut s);
    let msg: &mut dyn RecvMessage = &mut msg;
    msg.decode(&mut Bytes::from_static(b"decoded")).unwrap();
    msg.downcast_mut::<StringMutType>()
        .unwrap()
        .push("+modified");
    msg.decode(&mut Bytes::from_static(b"again")).unwrap();
    assert_eq!(msg.downcast_mut::<StringMutType>().unwrap().0, "again");
}

#[test]
fn downcast_mut_other_type_is_none() {
    let mut s = String::new();
    let mut msg = RecvMsg(&mut s);
    let msg: &mut dyn RecvMessage = &mut msg;
    assert!(msg.downcast_mut::<StrViewType>().is_none());
}

#[test]
fn downcast_mut_default_impl_is_none() {
    let msg: &mut dyn RecvMessage = &mut OpaqueMsg;
    assert!(msg.downcast_mut::<StringMutType>().is_none());
}

#[test]
fn downcast_mut_forwards_through_wrapper() {
    let mut s = String::from("a");
    {
        let mut msg = Wrapper(RecvMsg(&mut s));
        let msg: &mut dyn RecvMessage = &mut msg;
        msg.downcast_mut::<StringMutType>().unwrap().push("b");
    }
    assert_eq!(s, "ab");
}

// `downcast_mut` returns a reborrowed view handle by value rather than a
// mutable reference to the message's stored handle.  Writes through it modify
// the message in place (see `downcast_mut_modifies_message`), while reassigning
// the handle only changes the caller's local variable and cannot repoint the
// message at a shorter-lived value.
#[test]
fn overwriting_returned_view_does_not_repoint_message() {
    let mut long_lived = String::from("long");
    let mut recv_msg = RecvMsg(&mut long_lived);
    {
        let dyn_msg: &mut dyn RecvMessage = &mut recv_msg;
        let mut short_lived = String::from("short");
        if let Some(mut m) = dyn_msg.downcast_mut::<StringMutType>() {
            m.0 = &mut short_lived;
            m.push("-modified");
        }
        assert_eq!(short_lived, "short-modified");
    }
    recv_msg
        .decode(&mut Bytes::from_static(b"decoded"))
        .unwrap();
    assert_eq!(long_lived, "decoded");
}
