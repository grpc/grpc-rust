const _: () = ::protobuf::__internal::assert_compatible_gencode_version("0.36.2-release");
// This variable must not be referenced except by protobuf generated
// code.
pub(crate) static mut grpc__gcp__Endpoint_msg_init: ::protobuf::__internal::runtime::MiniTableInitPtr =
    ::protobuf::__internal::runtime::MiniTableInitPtr(::protobuf::__internal::runtime::MiniTablePtr::dangling());
#[allow(non_camel_case_types)]
pub struct Endpoint {
  inner: ::protobuf::__internal::runtime::OwnedMessageInner<Endpoint>
}

impl ::protobuf::Message for Endpoint {
  type MessageView<'msg> = EndpointView<'msg>;
  type MessageMut<'msg> = EndpointMut<'msg>;
}

impl ::std::default::Default for Endpoint {
  fn default() -> Self {
    Self::new()
  }
}

impl ::std::fmt::Debug for Endpoint {
  fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
    write!(f, "{}", ::protobuf::__internal::runtime::debug_string(self))
  }
}

// SAFETY:
// - `Endpoint` is `Sync` because it does not implement interior mutability.
//    Neither does `EndpointMut`.
unsafe impl ::std::marker::Sync for Endpoint {}

// SAFETY:
// - `Endpoint` is `Send` because it uniquely owns its arena and does
//   not use thread-local data.
unsafe impl ::std::marker::Send for Endpoint {}

impl ::protobuf::Proxied for Endpoint {
  type View<'msg> = EndpointView<'msg>;
}

impl ::protobuf::__internal::SealedInternal for Endpoint {}

impl ::protobuf::MutProxied for Endpoint {
  type Mut<'msg> = EndpointMut<'msg>;
}

#[derive(Copy, Clone)]
#[allow(dead_code)]
pub struct EndpointView<'msg> {
  inner: ::protobuf::__internal::runtime::MessageViewInner<'msg, Endpoint>,
}

impl<'msg> ::protobuf::__internal::SealedInternal for EndpointView<'msg> {}

impl<'msg> ::protobuf::MessageView<'msg> for EndpointView<'msg> {
  type Message = Endpoint;
}

impl ::std::fmt::Debug for EndpointView<'_> {
  fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
    write!(f, "{}", ::protobuf::__internal::runtime::debug_string(self))
  }
}

impl ::std::default::Default for EndpointView<'_> {
  fn default() -> EndpointView<'static> {
    ::protobuf::__internal::runtime::MessageViewInner::default().into()
  }
}

impl<'msg> From<::protobuf::__internal::runtime::MessageViewInner<'msg, Endpoint>> for EndpointView<'msg> {
  fn from(inner: ::protobuf::__internal::runtime::MessageViewInner<'msg, Endpoint>) -> Self {
    Self { inner }
  }
}

#[allow(dead_code)]
impl<'msg> EndpointView<'msg> {

  pub fn to_owned(&self) -> Endpoint {
    ::protobuf::IntoProxied::into_proxied(*self, ::protobuf::__internal::Private)
  }

  // ip_address: optional string
  pub fn ip_address(self) -> ::protobuf::View<'msg, ::protobuf::ProtoString> {
    let str_view = unsafe {
      self.inner.ptr().get_string_at_index(
        0, (b"").into()
      )
    };
    ::protobuf::ProtoStr::from_utf8_unchecked(unsafe { str_view.as_ref() })
  }

  // port: optional int32
  pub fn port(self) -> i32 {
    unsafe {
      // TODO: b/361751487: This .into() and .try_into() is only
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      // perfectly (and do an unchecked conversion for
      // i32->enum types, since even for closed enums we trust
      // upb to only return one of the named values).
      self.inner.ptr().get_i32_at_index(
        1, (0i32).into()
      ).try_into().unwrap()
    }
  }

  // protocol: optional enum grpc.gcp.NetworkProtocol
  pub fn protocol(self) -> super::grpc_gcp_handshaker_proto::NetworkProtocol {
    unsafe {
      // TODO: b/361751487: This .into() and .try_into() is only
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      // perfectly (and do an unchecked conversion for
      // i32->enum types, since even for closed enums we trust
      // upb to only return one of the named values).
      self.inner.ptr().get_i32_at_index(
        2, (super::grpc_gcp_handshaker_proto::NetworkProtocol::Unspecified).into()
      ).try_into().unwrap()
    }
  }

}

// SAFETY:
// - `EndpointView` is `Sync` because it does not support mutation.
unsafe impl ::std::marker::Sync for EndpointView<'_> {}

// SAFETY:
// - `EndpointView` is `Send` because while its alive a `EndpointMut` cannot.
// - `EndpointView` does not use thread-local data.
unsafe impl ::std::marker::Send for EndpointView<'_> {}

impl<'msg> ::protobuf::AsView for EndpointView<'msg> {
  type Proxied = Endpoint;
  fn as_view(&self) -> ::protobuf::View<'msg, Endpoint> {
    *self
  }
}

impl<'msg> ::protobuf::IntoView<'msg> for EndpointView<'msg> {
  fn into_view<'shorter>(self) -> EndpointView<'shorter>
  where
      'msg: 'shorter {
    self
  }
}

impl<'msg> ::protobuf::IntoProxied<Endpoint> for EndpointView<'msg> {
  fn into_proxied(self, _private: ::protobuf::__internal::Private) -> Endpoint {
    let mut dst = Endpoint::new();
    assert!(unsafe {
      dst.inner.ptr_mut().deep_copy(self.inner.ptr(), dst.inner.arena())
    });
    dst
  }
}

impl<'msg> ::protobuf::IntoProxied<Endpoint> for EndpointMut<'msg> {
  fn into_proxied(self, _private: ::protobuf::__internal::Private) -> Endpoint {
    ::protobuf::IntoProxied::into_proxied(::protobuf::IntoView::into_view(self), _private)
  }
}

impl ::protobuf::__internal::EntityType for Endpoint {
    type Tag = ::protobuf::__internal::entity_tag::MessageTag;
}

impl<'msg> ::protobuf::__internal::EntityType for EndpointView<'msg> {
    type Tag = ::protobuf::__internal::entity_tag::ViewProxyTag;
}

impl<'msg> ::protobuf::__internal::EntityType for EndpointMut<'msg> {
    type Tag = ::protobuf::__internal::entity_tag::MutProxyTag;
}

#[allow(dead_code)]
#[allow(non_camel_case_types)]
pub struct EndpointMut<'msg> {
  inner: ::protobuf::__internal::runtime::MessageMutInner<'msg, Endpoint>,
}

impl<'msg> ::protobuf::__internal::SealedInternal for EndpointMut<'msg> {}

impl<'msg> ::protobuf::MessageMut<'msg> for EndpointMut<'msg> {
  type Message = Endpoint;
}

impl ::std::fmt::Debug for EndpointMut<'_> {
  fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
    write!(f, "{}", ::protobuf::__internal::runtime::debug_string(self))
  }
}

impl<'msg> From<::protobuf::__internal::runtime::MessageMutInner<'msg, Endpoint>> for EndpointMut<'msg> {
  fn from(inner: ::protobuf::__internal::runtime::MessageMutInner<'msg, Endpoint>) -> Self {
    Self { inner }
  }
}

#[allow(dead_code)]
impl<'msg> EndpointMut<'msg> {

  #[doc(hidden)]
  pub fn as_message_mut_inner(&mut self, _private: ::protobuf::__internal::Private)
    -> ::protobuf::__internal::runtime::MessageMutInner<'msg, Endpoint> {
    self.inner.reborrow()
  }

  pub fn to_owned(&self) -> Endpoint {
    ::protobuf::AsView::as_view(self).to_owned()
  }

  // ip_address: optional string
  pub fn ip_address(&self) -> ::protobuf::View<'_, ::protobuf::ProtoString> {
    let str_view = unsafe {
      self.inner.ptr().get_string_at_index(
        0, (b"").into()
      )
    };
    ::protobuf::ProtoStr::from_utf8_unchecked(unsafe { str_view.as_ref() })
  }
  pub fn set_ip_address(&mut self, val: impl ::protobuf::IntoProxied<::protobuf::ProtoString>) {
    unsafe {
      ::protobuf::__internal::runtime::message_set_string_field(
        ::protobuf::AsMut::as_mut(self).inner,
        0,
        val);
    }
  }

  // port: optional int32
  pub fn port(&self) -> i32 {
    unsafe {
      // TODO: b/361751487: This .into() and .try_into() is only
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      // perfectly (and do an unchecked conversion for
      // i32->enum types, since even for closed enums we trust
      // upb to only return one of the named values).
      self.inner.ptr().get_i32_at_index(
        1, (0i32).into()
      ).try_into().unwrap()
    }
  }
  pub fn set_port(&mut self, val: i32) {
    unsafe {
      // TODO: b/361751487: This .into() is only here
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      //perfectly.
      self.inner.ptr_mut().set_base_field_i32_at_index(
        1, val.into()
      )
    }
  }

  // protocol: optional enum grpc.gcp.NetworkProtocol
  pub fn protocol(&self) -> super::grpc_gcp_handshaker_proto::NetworkProtocol {
    unsafe {
      // TODO: b/361751487: This .into() and .try_into() is only
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      // perfectly (and do an unchecked conversion for
      // i32->enum types, since even for closed enums we trust
      // upb to only return one of the named values).
      self.inner.ptr().get_i32_at_index(
        2, (super::grpc_gcp_handshaker_proto::NetworkProtocol::Unspecified).into()
      ).try_into().unwrap()
    }
  }
  pub fn set_protocol(&mut self, val: super::grpc_gcp_handshaker_proto::NetworkProtocol) {
    unsafe {
      // TODO: b/361751487: This .into() is only here
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      //perfectly.
      self.inner.ptr_mut().set_base_field_i32_at_index(
        2, val.into()
      )
    }
  }

}

// SAFETY:
// - `EndpointMut` does not perform any shared mutation.
unsafe impl ::std::marker::Send for EndpointMut<'_> {}

// SAFETY:
// - `EndpointMut` does not perform any shared mutation.
unsafe impl ::std::marker::Sync for EndpointMut<'_> {}

impl<'msg> ::protobuf::AsView for EndpointMut<'msg> {
  type Proxied = Endpoint;
  fn as_view(&self) -> ::protobuf::View<'_, Endpoint> {
    self.inner.as_view().into()
  }
}

impl<'msg> ::protobuf::IntoView<'msg> for EndpointMut<'msg> {
  fn into_view<'shorter>(self) -> ::protobuf::View<'shorter, Endpoint>
  where
      'msg: 'shorter {
    self.inner.as_view().into()
  }
}

impl<'msg> ::protobuf::AsMut for EndpointMut<'msg> {
  type MutProxied = Endpoint;
  fn as_mut(&mut self) -> EndpointMut<'msg> {
    self.inner.reborrow().into()
  }
}

impl<'msg> ::protobuf::IntoMut<'msg> for EndpointMut<'msg> {
  fn into_mut<'shorter>(self) -> EndpointMut<'shorter>
  where
      'msg: 'shorter {
    self
  }
}

#[allow(dead_code)]
impl Endpoint {
  pub fn new() -> Self {
    Self { inner: ::protobuf::__internal::runtime::OwnedMessageInner::<Self>::new() }
  }


  #[doc(hidden)]
  pub fn as_message_mut_inner(&mut self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessageMutInner<'_, Endpoint> {
    ::protobuf::__internal::runtime::MessageMutInner::mut_of_owned(&mut self.inner)
  }

  pub fn as_view(&self) -> EndpointView<'_> {
    ::protobuf::__internal::runtime::MessageViewInner::view_of_owned(&self.inner).into()
  }

  pub fn as_mut(&mut self) -> EndpointMut<'_> {
    ::protobuf::__internal::runtime::MessageMutInner::mut_of_owned(&mut self.inner).into()
  }

  // ip_address: optional string
  pub fn ip_address(&self) -> ::protobuf::View<'_, ::protobuf::ProtoString> {
    let str_view = unsafe {
      self.inner.ptr().get_string_at_index(
        0, (b"").into()
      )
    };
    ::protobuf::ProtoStr::from_utf8_unchecked(unsafe { str_view.as_ref() })
  }
  pub fn set_ip_address(&mut self, val: impl ::protobuf::IntoProxied<::protobuf::ProtoString>) {
    unsafe {
      ::protobuf::__internal::runtime::message_set_string_field(
        ::protobuf::AsMut::as_mut(self).inner,
        0,
        val);
    }
  }

  // port: optional int32
  pub fn port(&self) -> i32 {
    unsafe {
      // TODO: b/361751487: This .into() and .try_into() is only
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      // perfectly (and do an unchecked conversion for
      // i32->enum types, since even for closed enums we trust
      // upb to only return one of the named values).
      self.inner.ptr().get_i32_at_index(
        1, (0i32).into()
      ).try_into().unwrap()
    }
  }
  pub fn set_port(&mut self, val: i32) {
    unsafe {
      // TODO: b/361751487: This .into() is only here
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      //perfectly.
      self.inner.ptr_mut().set_base_field_i32_at_index(
        1, val.into()
      )
    }
  }

  // protocol: optional enum grpc.gcp.NetworkProtocol
  pub fn protocol(&self) -> super::grpc_gcp_handshaker_proto::NetworkProtocol {
    unsafe {
      // TODO: b/361751487: This .into() and .try_into() is only
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      // perfectly (and do an unchecked conversion for
      // i32->enum types, since even for closed enums we trust
      // upb to only return one of the named values).
      self.inner.ptr().get_i32_at_index(
        2, (super::grpc_gcp_handshaker_proto::NetworkProtocol::Unspecified).into()
      ).try_into().unwrap()
    }
  }
  pub fn set_protocol(&mut self, val: super::grpc_gcp_handshaker_proto::NetworkProtocol) {
    unsafe {
      // TODO: b/361751487: This .into() is only here
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      //perfectly.
      self.inner.ptr_mut().set_base_field_i32_at_index(
        2, val.into()
      )
    }
  }

}  // impl Endpoint

impl ::std::ops::Drop for Endpoint {
  #[inline]
  fn drop(&mut self) {
  }
}

impl ::std::clone::Clone for Endpoint {
  fn clone(&self) -> Self {
    self.as_view().to_owned()
  }
}

impl ::protobuf::AsView for Endpoint {
  type Proxied = Self;
  fn as_view(&self) -> EndpointView<'_> {
    self.as_view()
  }
}

impl ::protobuf::AsMut for Endpoint {
  type MutProxied = Self;
  fn as_mut(&mut self) -> EndpointMut<'_> {
    self.as_mut()
  }
}

unsafe impl ::protobuf::__internal::runtime::AssociatedMiniTable for Endpoint {
  fn mini_table() -> ::protobuf::__internal::runtime::MiniTablePtr {
    static ONCE_LOCK: ::std::sync::OnceLock<::protobuf::__internal::runtime::MiniTableInitPtr> =
        ::std::sync::OnceLock::new();
    unsafe {
      ONCE_LOCK.get_or_init(|| {
        super::grpc_gcp_handshaker_proto::grpc__gcp__Endpoint_msg_init.0 =
            ::protobuf::__internal::runtime::build_mini_table("$1X(P.P");
        ::protobuf::__internal::runtime::link_mini_table(
            super::grpc_gcp_handshaker_proto::grpc__gcp__Endpoint_msg_init.0, &[], &[]);
        ::protobuf::__internal::runtime::MiniTableInitPtr(super::grpc_gcp_handshaker_proto::grpc__gcp__Endpoint_msg_init.0)
      }).0
    }
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetArena for Endpoint {
  fn get_arena(&mut self, _private: ::protobuf::__internal::Private) -> &::protobuf::__internal::runtime::Arena {
    self.inner.arena()
  }
}

unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtrMut for Endpoint {
  type Msg = Endpoint;
  fn get_ptr_mut(&mut self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<Endpoint> {
    self.inner.ptr_mut()
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtr for Endpoint {
  type Msg = Endpoint;
  fn get_ptr(&self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<Endpoint> {
    self.inner.ptr()
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtrMut for EndpointMut<'_> {
  type Msg = Endpoint;
  fn get_ptr_mut(&mut self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<Endpoint> {
    self.inner.ptr_mut()
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtr for EndpointMut<'_> {
  type Msg = Endpoint;
  fn get_ptr(&self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<Endpoint> {
    self.inner.ptr()
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtr for EndpointView<'_> {
  type Msg = Endpoint;
  fn get_ptr(&self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<Endpoint> {
    self.inner.ptr()
  }
}

unsafe impl ::protobuf::__internal::runtime::UpbGetArena for EndpointMut<'_> {
  fn get_arena(&mut self, _private: ::protobuf::__internal::Private) -> &::protobuf::__internal::runtime::Arena {
    self.inner.arena()
  }
}



// This variable must not be referenced except by protobuf generated
// code.
pub(crate) static mut grpc__gcp__Identity_msg_init: ::protobuf::__internal::runtime::MiniTableInitPtr =
    ::protobuf::__internal::runtime::MiniTableInitPtr(::protobuf::__internal::runtime::MiniTablePtr::dangling());
#[allow(non_camel_case_types)]
pub struct Identity {
  inner: ::protobuf::__internal::runtime::OwnedMessageInner<Identity>
}

impl ::protobuf::Message for Identity {
  type MessageView<'msg> = IdentityView<'msg>;
  type MessageMut<'msg> = IdentityMut<'msg>;
}

impl ::std::default::Default for Identity {
  fn default() -> Self {
    Self::new()
  }
}

impl ::std::fmt::Debug for Identity {
  fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
    write!(f, "{}", ::protobuf::__internal::runtime::debug_string(self))
  }
}

// SAFETY:
// - `Identity` is `Sync` because it does not implement interior mutability.
//    Neither does `IdentityMut`.
unsafe impl ::std::marker::Sync for Identity {}

// SAFETY:
// - `Identity` is `Send` because it uniquely owns its arena and does
//   not use thread-local data.
unsafe impl ::std::marker::Send for Identity {}

impl ::protobuf::Proxied for Identity {
  type View<'msg> = IdentityView<'msg>;
}

impl ::protobuf::__internal::SealedInternal for Identity {}

impl ::protobuf::MutProxied for Identity {
  type Mut<'msg> = IdentityMut<'msg>;
}

#[derive(Copy, Clone)]
#[allow(dead_code)]
pub struct IdentityView<'msg> {
  inner: ::protobuf::__internal::runtime::MessageViewInner<'msg, Identity>,
}

impl<'msg> ::protobuf::__internal::SealedInternal for IdentityView<'msg> {}

impl<'msg> ::protobuf::MessageView<'msg> for IdentityView<'msg> {
  type Message = Identity;
}

impl ::std::fmt::Debug for IdentityView<'_> {
  fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
    write!(f, "{}", ::protobuf::__internal::runtime::debug_string(self))
  }
}

impl ::std::default::Default for IdentityView<'_> {
  fn default() -> IdentityView<'static> {
    ::protobuf::__internal::runtime::MessageViewInner::default().into()
  }
}

impl<'msg> From<::protobuf::__internal::runtime::MessageViewInner<'msg, Identity>> for IdentityView<'msg> {
  fn from(inner: ::protobuf::__internal::runtime::MessageViewInner<'msg, Identity>) -> Self {
    Self { inner }
  }
}

#[allow(dead_code)]
impl<'msg> IdentityView<'msg> {

  pub fn to_owned(&self) -> Identity {
    ::protobuf::IntoProxied::into_proxied(*self, ::protobuf::__internal::Private)
  }

  // service_account: optional string
  pub fn has_service_account(self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(0)
    }
  }
  pub fn service_account_opt(self) -> ::std::option::Option<&'msg ::protobuf::ProtoStr> {
    self.has_service_account().then(|| self.service_account())
  }
  pub fn service_account(self) -> ::protobuf::View<'msg, ::protobuf::ProtoString> {
    let str_view = unsafe {
      self.inner.ptr().get_string_at_index(
        0, (b"").into()
      )
    };
    ::protobuf::ProtoStr::from_utf8_unchecked(unsafe { str_view.as_ref() })
  }

  // hostname: optional string
  pub fn has_hostname(self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(1)
    }
  }
  pub fn hostname_opt(self) -> ::std::option::Option<&'msg ::protobuf::ProtoStr> {
    self.has_hostname().then(|| self.hostname())
  }
  pub fn hostname(self) -> ::protobuf::View<'msg, ::protobuf::ProtoString> {
    let str_view = unsafe {
      self.inner.ptr().get_string_at_index(
        1, (b"").into()
      )
    };
    ::protobuf::ProtoStr::from_utf8_unchecked(unsafe { str_view.as_ref() })
  }

  // attributes: repeated message grpc.gcp.Identity.AttributesEntry
  pub fn attributes(self)
    -> ::protobuf::MapView<'msg, ::protobuf::ProtoString, ::protobuf::ProtoString> {
    unsafe {
      <Self as ::protobuf::__internal::runtime::UpbGetMessagePtr>::get_ptr(&self, ::protobuf::__internal::Private)
        .get_map_at_index(2)
        .map_or_else(
          ::protobuf::__internal::runtime::empty_map::<::protobuf::ProtoString, ::protobuf::ProtoString>,
          |raw| ::protobuf::MapView::from_raw(::protobuf::__internal::Private, raw)
        )
    }
  }

  pub fn identity_oneof(self) -> super::grpc_gcp_handshaker_proto::identity::IdentityOneofOneof<'msg> {
    match self.identity_oneof_case() {
      super::grpc_gcp_handshaker_proto::identity::IdentityOneofCase::ServiceAccount =>
          super::grpc_gcp_handshaker_proto::identity::IdentityOneofOneof::ServiceAccount(self.service_account()),
      super::grpc_gcp_handshaker_proto::identity::IdentityOneofCase::Hostname =>
          super::grpc_gcp_handshaker_proto::identity::IdentityOneofOneof::Hostname(self.hostname()),
      _ => super::grpc_gcp_handshaker_proto::identity::IdentityOneofOneof::not_set(std::marker::PhantomData)
    }
  }

  pub fn identity_oneof_case(self) -> super::grpc_gcp_handshaker_proto::identity::IdentityOneofCase {
    unsafe {
      let field_num = <Self as ::protobuf::__internal::runtime::UpbGetMessagePtr>::get_ptr(
          &self, ::protobuf::__internal::Private)
          .which_oneof_field_number_by_index(0);
      super::grpc_gcp_handshaker_proto::identity::IdentityOneofCase::try_from(field_num).unwrap_unchecked()
    }
  }
}

// SAFETY:
// - `IdentityView` is `Sync` because it does not support mutation.
unsafe impl ::std::marker::Sync for IdentityView<'_> {}

// SAFETY:
// - `IdentityView` is `Send` because while its alive a `IdentityMut` cannot.
// - `IdentityView` does not use thread-local data.
unsafe impl ::std::marker::Send for IdentityView<'_> {}

impl<'msg> ::protobuf::AsView for IdentityView<'msg> {
  type Proxied = Identity;
  fn as_view(&self) -> ::protobuf::View<'msg, Identity> {
    *self
  }
}

impl<'msg> ::protobuf::IntoView<'msg> for IdentityView<'msg> {
  fn into_view<'shorter>(self) -> IdentityView<'shorter>
  where
      'msg: 'shorter {
    self
  }
}

impl<'msg> ::protobuf::IntoProxied<Identity> for IdentityView<'msg> {
  fn into_proxied(self, _private: ::protobuf::__internal::Private) -> Identity {
    let mut dst = Identity::new();
    assert!(unsafe {
      dst.inner.ptr_mut().deep_copy(self.inner.ptr(), dst.inner.arena())
    });
    dst
  }
}

impl<'msg> ::protobuf::IntoProxied<Identity> for IdentityMut<'msg> {
  fn into_proxied(self, _private: ::protobuf::__internal::Private) -> Identity {
    ::protobuf::IntoProxied::into_proxied(::protobuf::IntoView::into_view(self), _private)
  }
}

impl ::protobuf::__internal::EntityType for Identity {
    type Tag = ::protobuf::__internal::entity_tag::MessageTag;
}

impl<'msg> ::protobuf::__internal::EntityType for IdentityView<'msg> {
    type Tag = ::protobuf::__internal::entity_tag::ViewProxyTag;
}

impl<'msg> ::protobuf::__internal::EntityType for IdentityMut<'msg> {
    type Tag = ::protobuf::__internal::entity_tag::MutProxyTag;
}

#[allow(dead_code)]
#[allow(non_camel_case_types)]
pub struct IdentityMut<'msg> {
  inner: ::protobuf::__internal::runtime::MessageMutInner<'msg, Identity>,
}

impl<'msg> ::protobuf::__internal::SealedInternal for IdentityMut<'msg> {}

impl<'msg> ::protobuf::MessageMut<'msg> for IdentityMut<'msg> {
  type Message = Identity;
}

impl ::std::fmt::Debug for IdentityMut<'_> {
  fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
    write!(f, "{}", ::protobuf::__internal::runtime::debug_string(self))
  }
}

impl<'msg> From<::protobuf::__internal::runtime::MessageMutInner<'msg, Identity>> for IdentityMut<'msg> {
  fn from(inner: ::protobuf::__internal::runtime::MessageMutInner<'msg, Identity>) -> Self {
    Self { inner }
  }
}

#[allow(dead_code)]
impl<'msg> IdentityMut<'msg> {

  #[doc(hidden)]
  pub fn as_message_mut_inner(&mut self, _private: ::protobuf::__internal::Private)
    -> ::protobuf::__internal::runtime::MessageMutInner<'msg, Identity> {
    self.inner.reborrow()
  }

  pub fn to_owned(&self) -> Identity {
    ::protobuf::AsView::as_view(self).to_owned()
  }

  // service_account: optional string
  pub fn has_service_account(&self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(0)
    }
  }
  pub fn clear_service_account(&mut self) {
    unsafe {
      self.inner.ptr().clear_field_at_index(
        0
      );
    }
  }
  pub fn service_account_opt(&self) -> ::std::option::Option<&'_ ::protobuf::ProtoStr> {
    self.has_service_account().then(|| self.service_account())
  }
  pub fn service_account(&self) -> ::protobuf::View<'_, ::protobuf::ProtoString> {
    let str_view = unsafe {
      self.inner.ptr().get_string_at_index(
        0, (b"").into()
      )
    };
    ::protobuf::ProtoStr::from_utf8_unchecked(unsafe { str_view.as_ref() })
  }
  pub fn set_service_account(&mut self, val: impl ::protobuf::IntoProxied<::protobuf::ProtoString>) {
    unsafe {
      ::protobuf::__internal::runtime::message_set_string_field(
        ::protobuf::AsMut::as_mut(self).inner,
        0,
        val);
    }
  }

  // hostname: optional string
  pub fn has_hostname(&self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(1)
    }
  }
  pub fn clear_hostname(&mut self) {
    unsafe {
      self.inner.ptr().clear_field_at_index(
        1
      );
    }
  }
  pub fn hostname_opt(&self) -> ::std::option::Option<&'_ ::protobuf::ProtoStr> {
    self.has_hostname().then(|| self.hostname())
  }
  pub fn hostname(&self) -> ::protobuf::View<'_, ::protobuf::ProtoString> {
    let str_view = unsafe {
      self.inner.ptr().get_string_at_index(
        1, (b"").into()
      )
    };
    ::protobuf::ProtoStr::from_utf8_unchecked(unsafe { str_view.as_ref() })
  }
  pub fn set_hostname(&mut self, val: impl ::protobuf::IntoProxied<::protobuf::ProtoString>) {
    unsafe {
      ::protobuf::__internal::runtime::message_set_string_field(
        ::protobuf::AsMut::as_mut(self).inner,
        1,
        val);
    }
  }

  // attributes: repeated message grpc.gcp.Identity.AttributesEntry
  pub fn attributes(&self)
    -> ::protobuf::MapView<'_, ::protobuf::ProtoString, ::protobuf::ProtoString> {
    unsafe {
      <Self as ::protobuf::__internal::runtime::UpbGetMessagePtr>::get_ptr(&self, ::protobuf::__internal::Private)
        .get_map_at_index(2)
        .map_or_else(
          ::protobuf::__internal::runtime::empty_map::<::protobuf::ProtoString, ::protobuf::ProtoString>,
          |raw| ::protobuf::MapView::from_raw(::protobuf::__internal::Private, raw)
        )
    }
  }
  pub fn attributes_mut(&mut self)
    -> ::protobuf::MapMut<'_, ::protobuf::ProtoString, ::protobuf::ProtoString> {
    unsafe {
      let raw_map = <Self as ::protobuf::__internal::runtime::UpbGetMessagePtrMut>::get_ptr_mut(self, ::protobuf::__internal::Private)
        .get_or_create_mutable_map_at_index(
          2, self.inner.arena()).unwrap();
      let inner = ::protobuf::__internal::runtime::InnerMapMut::new(
        raw_map, self.inner.arena());
      ::protobuf::MapMut::from_inner(::protobuf::__internal::Private, inner)
    }
  }
  pub fn set_attributes(
      &mut self,
      src: impl ::protobuf::IntoProxied<::protobuf::Map<::protobuf::ProtoString, ::protobuf::ProtoString>>) {
    unsafe {
      ::protobuf::__internal::runtime::message_set_map_field(
        ::protobuf::AsMut::as_mut(self).inner,
        2,
        src);
    }
  }

  pub fn identity_oneof(&self) -> super::grpc_gcp_handshaker_proto::identity::IdentityOneofOneof<'_> {
    match &self.identity_oneof_case() {
      super::grpc_gcp_handshaker_proto::identity::IdentityOneofCase::ServiceAccount =>
          super::grpc_gcp_handshaker_proto::identity::IdentityOneofOneof::ServiceAccount(self.service_account()),
      super::grpc_gcp_handshaker_proto::identity::IdentityOneofCase::Hostname =>
          super::grpc_gcp_handshaker_proto::identity::IdentityOneofOneof::Hostname(self.hostname()),
      _ => super::grpc_gcp_handshaker_proto::identity::IdentityOneofOneof::not_set(std::marker::PhantomData)
    }
  }

  pub fn identity_oneof_case(&self) -> super::grpc_gcp_handshaker_proto::identity::IdentityOneofCase {
    unsafe {
      let field_num = <Self as ::protobuf::__internal::runtime::UpbGetMessagePtr>::get_ptr(
          &self, ::protobuf::__internal::Private)
          .which_oneof_field_number_by_index(0);
      super::grpc_gcp_handshaker_proto::identity::IdentityOneofCase::try_from(field_num).unwrap_unchecked()
    }
  }
}

// SAFETY:
// - `IdentityMut` does not perform any shared mutation.
unsafe impl ::std::marker::Send for IdentityMut<'_> {}

// SAFETY:
// - `IdentityMut` does not perform any shared mutation.
unsafe impl ::std::marker::Sync for IdentityMut<'_> {}

impl<'msg> ::protobuf::AsView for IdentityMut<'msg> {
  type Proxied = Identity;
  fn as_view(&self) -> ::protobuf::View<'_, Identity> {
    self.inner.as_view().into()
  }
}

impl<'msg> ::protobuf::IntoView<'msg> for IdentityMut<'msg> {
  fn into_view<'shorter>(self) -> ::protobuf::View<'shorter, Identity>
  where
      'msg: 'shorter {
    self.inner.as_view().into()
  }
}

impl<'msg> ::protobuf::AsMut for IdentityMut<'msg> {
  type MutProxied = Identity;
  fn as_mut(&mut self) -> IdentityMut<'msg> {
    self.inner.reborrow().into()
  }
}

impl<'msg> ::protobuf::IntoMut<'msg> for IdentityMut<'msg> {
  fn into_mut<'shorter>(self) -> IdentityMut<'shorter>
  where
      'msg: 'shorter {
    self
  }
}

#[allow(dead_code)]
impl Identity {
  pub fn new() -> Self {
    Self { inner: ::protobuf::__internal::runtime::OwnedMessageInner::<Self>::new() }
  }


  #[doc(hidden)]
  pub fn as_message_mut_inner(&mut self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessageMutInner<'_, Identity> {
    ::protobuf::__internal::runtime::MessageMutInner::mut_of_owned(&mut self.inner)
  }

  pub fn as_view(&self) -> IdentityView<'_> {
    ::protobuf::__internal::runtime::MessageViewInner::view_of_owned(&self.inner).into()
  }

  pub fn as_mut(&mut self) -> IdentityMut<'_> {
    ::protobuf::__internal::runtime::MessageMutInner::mut_of_owned(&mut self.inner).into()
  }

  // service_account: optional string
  pub fn has_service_account(&self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(0)
    }
  }
  pub fn clear_service_account(&mut self) {
    unsafe {
      self.inner.ptr().clear_field_at_index(
        0
      );
    }
  }
  pub fn service_account_opt(&self) -> ::std::option::Option<&'_ ::protobuf::ProtoStr> {
    self.has_service_account().then(|| self.service_account())
  }
  pub fn service_account(&self) -> ::protobuf::View<'_, ::protobuf::ProtoString> {
    let str_view = unsafe {
      self.inner.ptr().get_string_at_index(
        0, (b"").into()
      )
    };
    ::protobuf::ProtoStr::from_utf8_unchecked(unsafe { str_view.as_ref() })
  }
  pub fn set_service_account(&mut self, val: impl ::protobuf::IntoProxied<::protobuf::ProtoString>) {
    unsafe {
      ::protobuf::__internal::runtime::message_set_string_field(
        ::protobuf::AsMut::as_mut(self).inner,
        0,
        val);
    }
  }

  // hostname: optional string
  pub fn has_hostname(&self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(1)
    }
  }
  pub fn clear_hostname(&mut self) {
    unsafe {
      self.inner.ptr().clear_field_at_index(
        1
      );
    }
  }
  pub fn hostname_opt(&self) -> ::std::option::Option<&'_ ::protobuf::ProtoStr> {
    self.has_hostname().then(|| self.hostname())
  }
  pub fn hostname(&self) -> ::protobuf::View<'_, ::protobuf::ProtoString> {
    let str_view = unsafe {
      self.inner.ptr().get_string_at_index(
        1, (b"").into()
      )
    };
    ::protobuf::ProtoStr::from_utf8_unchecked(unsafe { str_view.as_ref() })
  }
  pub fn set_hostname(&mut self, val: impl ::protobuf::IntoProxied<::protobuf::ProtoString>) {
    unsafe {
      ::protobuf::__internal::runtime::message_set_string_field(
        ::protobuf::AsMut::as_mut(self).inner,
        1,
        val);
    }
  }

  // attributes: repeated message grpc.gcp.Identity.AttributesEntry
  pub fn attributes(&self)
    -> ::protobuf::MapView<'_, ::protobuf::ProtoString, ::protobuf::ProtoString> {
    unsafe {
      <Self as ::protobuf::__internal::runtime::UpbGetMessagePtr>::get_ptr(&self, ::protobuf::__internal::Private)
        .get_map_at_index(2)
        .map_or_else(
          ::protobuf::__internal::runtime::empty_map::<::protobuf::ProtoString, ::protobuf::ProtoString>,
          |raw| ::protobuf::MapView::from_raw(::protobuf::__internal::Private, raw)
        )
    }
  }
  pub fn attributes_mut(&mut self)
    -> ::protobuf::MapMut<'_, ::protobuf::ProtoString, ::protobuf::ProtoString> {
    unsafe {
      let raw_map = <Self as ::protobuf::__internal::runtime::UpbGetMessagePtrMut>::get_ptr_mut(self, ::protobuf::__internal::Private)
        .get_or_create_mutable_map_at_index(
          2, self.inner.arena()).unwrap();
      let inner = ::protobuf::__internal::runtime::InnerMapMut::new(
        raw_map, self.inner.arena());
      ::protobuf::MapMut::from_inner(::protobuf::__internal::Private, inner)
    }
  }
  pub fn set_attributes(
      &mut self,
      src: impl ::protobuf::IntoProxied<::protobuf::Map<::protobuf::ProtoString, ::protobuf::ProtoString>>) {
    unsafe {
      ::protobuf::__internal::runtime::message_set_map_field(
        ::protobuf::AsMut::as_mut(self).inner,
        2,
        src);
    }
  }

  pub fn identity_oneof(&self) -> super::grpc_gcp_handshaker_proto::identity::IdentityOneofOneof<'_> {
    match &self.identity_oneof_case() {
      super::grpc_gcp_handshaker_proto::identity::IdentityOneofCase::ServiceAccount =>
          super::grpc_gcp_handshaker_proto::identity::IdentityOneofOneof::ServiceAccount(self.service_account()),
      super::grpc_gcp_handshaker_proto::identity::IdentityOneofCase::Hostname =>
          super::grpc_gcp_handshaker_proto::identity::IdentityOneofOneof::Hostname(self.hostname()),
      _ => super::grpc_gcp_handshaker_proto::identity::IdentityOneofOneof::not_set(std::marker::PhantomData)
    }
  }

  pub fn identity_oneof_case(&self) -> super::grpc_gcp_handshaker_proto::identity::IdentityOneofCase {
    unsafe {
      let field_num = <Self as ::protobuf::__internal::runtime::UpbGetMessagePtr>::get_ptr(
          &self, ::protobuf::__internal::Private)
          .which_oneof_field_number_by_index(0);
      super::grpc_gcp_handshaker_proto::identity::IdentityOneofCase::try_from(field_num).unwrap_unchecked()
    }
  }
}  // impl Identity

impl ::std::ops::Drop for Identity {
  #[inline]
  fn drop(&mut self) {
  }
}

impl ::std::clone::Clone for Identity {
  fn clone(&self) -> Self {
    self.as_view().to_owned()
  }
}

impl ::protobuf::AsView for Identity {
  type Proxied = Self;
  fn as_view(&self) -> IdentityView<'_> {
    self.as_view()
  }
}

impl ::protobuf::AsMut for Identity {
  type MutProxied = Self;
  fn as_mut(&mut self) -> IdentityMut<'_> {
    self.as_mut()
  }
}

unsafe impl ::protobuf::__internal::runtime::AssociatedMiniTable for Identity {
  fn mini_table() -> ::protobuf::__internal::runtime::MiniTablePtr {
    static ONCE_LOCK: ::std::sync::OnceLock<::protobuf::__internal::runtime::MiniTableInitPtr> =
        ::std::sync::OnceLock::new();
    unsafe {
      ONCE_LOCK.get_or_init(|| {
        super::grpc_gcp_handshaker_proto::grpc__gcp__Identity_msg_init.0 =
            ::protobuf::__internal::runtime::build_mini_table("$1T1TG^!|#");
        ::protobuf::__internal::runtime::link_mini_table(
            super::grpc_gcp_handshaker_proto::grpc__gcp__Identity_msg_init.0, &[<super::grpc_gcp_handshaker_proto::identity::AttributesEntry as ::protobuf::__internal::runtime::AssociatedMiniTable>::mini_table(),
            ], &[]);
        ::protobuf::__internal::runtime::MiniTableInitPtr(super::grpc_gcp_handshaker_proto::grpc__gcp__Identity_msg_init.0)
      }).0
    }
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetArena for Identity {
  fn get_arena(&mut self, _private: ::protobuf::__internal::Private) -> &::protobuf::__internal::runtime::Arena {
    self.inner.arena()
  }
}

unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtrMut for Identity {
  type Msg = Identity;
  fn get_ptr_mut(&mut self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<Identity> {
    self.inner.ptr_mut()
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtr for Identity {
  type Msg = Identity;
  fn get_ptr(&self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<Identity> {
    self.inner.ptr()
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtrMut for IdentityMut<'_> {
  type Msg = Identity;
  fn get_ptr_mut(&mut self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<Identity> {
    self.inner.ptr_mut()
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtr for IdentityMut<'_> {
  type Msg = Identity;
  fn get_ptr(&self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<Identity> {
    self.inner.ptr()
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtr for IdentityView<'_> {
  type Msg = Identity;
  fn get_ptr(&self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<Identity> {
    self.inner.ptr()
  }
}

unsafe impl ::protobuf::__internal::runtime::UpbGetArena for IdentityMut<'_> {
  fn get_arena(&mut self, _private: ::protobuf::__internal::Private) -> &::protobuf::__internal::runtime::Arena {
    self.inner.arena()
  }
}

pub mod identity {// This variable must not be referenced except by protobuf generated
// code.
pub(crate) static mut grpc__gcp__Identity__AttributesEntry_msg_init: ::protobuf::__internal::runtime::MiniTableInitPtr =
    ::protobuf::__internal::runtime::MiniTableInitPtr(::protobuf::__internal::runtime::MiniTablePtr::dangling());
#[allow(dead_code)]
pub(super) struct AttributesEntry;

unsafe impl ::protobuf::__internal::runtime::AssociatedMiniTable for AttributesEntry {
  fn mini_table() -> ::protobuf::__internal::runtime::MiniTablePtr {
    static ONCE_LOCK: ::std::sync::OnceLock<::protobuf::__internal::runtime::MiniTableInitPtr> =
        ::std::sync::OnceLock::new();
    unsafe {
      ONCE_LOCK.get_or_init(|| {
        super::super::grpc_gcp_handshaker_proto::identity::grpc__gcp__Identity__AttributesEntry_msg_init.0 =
            ::protobuf::__internal::runtime::build_mini_table("%1X1X");
        ::protobuf::__internal::runtime::link_mini_table(
            super::super::grpc_gcp_handshaker_proto::identity::grpc__gcp__Identity__AttributesEntry_msg_init.0, &[], &[]);
        ::protobuf::__internal::runtime::MiniTableInitPtr(super::super::grpc_gcp_handshaker_proto::identity::grpc__gcp__Identity__AttributesEntry_msg_init.0)
      }).0
    }
  }
}

#[non_exhaustive]
#[derive(Debug, Clone, Copy)]
#[allow(dead_code)]
#[repr(u32)]
pub enum IdentityOneofOneof<'msg> {
  ServiceAccount(&'msg ::protobuf::ProtoStr) = 1,
  Hostname(&'msg ::protobuf::ProtoStr) = 2,

  not_set(std::marker::PhantomData<&'msg ()>) = 0
}
#[repr(C)]
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
#[non_exhaustive]
#[allow(dead_code)]
pub enum IdentityOneofCase {
  ServiceAccount = 1,
  Hostname = 2,

  not_set = 0
}

impl IdentityOneofCase {
  #[allow(dead_code)]
  pub(crate) fn try_from(v: u32) -> ::std::option::Option<IdentityOneofCase> {
    match v {
      0 => Some(IdentityOneofCase::not_set),
      1 => Some(IdentityOneofCase::ServiceAccount),
      2 => Some(IdentityOneofCase::Hostname),
      _ => None
    }
  }
}
}  // pub mod identity


// This variable must not be referenced except by protobuf generated
// code.
pub(crate) static mut grpc__gcp__StartClientHandshakeReq_msg_init: ::protobuf::__internal::runtime::MiniTableInitPtr =
    ::protobuf::__internal::runtime::MiniTableInitPtr(::protobuf::__internal::runtime::MiniTablePtr::dangling());
#[allow(non_camel_case_types)]
pub struct StartClientHandshakeReq {
  inner: ::protobuf::__internal::runtime::OwnedMessageInner<StartClientHandshakeReq>
}

impl ::protobuf::Message for StartClientHandshakeReq {
  type MessageView<'msg> = StartClientHandshakeReqView<'msg>;
  type MessageMut<'msg> = StartClientHandshakeReqMut<'msg>;
}

impl ::std::default::Default for StartClientHandshakeReq {
  fn default() -> Self {
    Self::new()
  }
}

impl ::std::fmt::Debug for StartClientHandshakeReq {
  fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
    write!(f, "{}", ::protobuf::__internal::runtime::debug_string(self))
  }
}

// SAFETY:
// - `StartClientHandshakeReq` is `Sync` because it does not implement interior mutability.
//    Neither does `StartClientHandshakeReqMut`.
unsafe impl ::std::marker::Sync for StartClientHandshakeReq {}

// SAFETY:
// - `StartClientHandshakeReq` is `Send` because it uniquely owns its arena and does
//   not use thread-local data.
unsafe impl ::std::marker::Send for StartClientHandshakeReq {}

impl ::protobuf::Proxied for StartClientHandshakeReq {
  type View<'msg> = StartClientHandshakeReqView<'msg>;
}

impl ::protobuf::__internal::SealedInternal for StartClientHandshakeReq {}

impl ::protobuf::MutProxied for StartClientHandshakeReq {
  type Mut<'msg> = StartClientHandshakeReqMut<'msg>;
}

#[derive(Copy, Clone)]
#[allow(dead_code)]
pub struct StartClientHandshakeReqView<'msg> {
  inner: ::protobuf::__internal::runtime::MessageViewInner<'msg, StartClientHandshakeReq>,
}

impl<'msg> ::protobuf::__internal::SealedInternal for StartClientHandshakeReqView<'msg> {}

impl<'msg> ::protobuf::MessageView<'msg> for StartClientHandshakeReqView<'msg> {
  type Message = StartClientHandshakeReq;
}

impl ::std::fmt::Debug for StartClientHandshakeReqView<'_> {
  fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
    write!(f, "{}", ::protobuf::__internal::runtime::debug_string(self))
  }
}

impl ::std::default::Default for StartClientHandshakeReqView<'_> {
  fn default() -> StartClientHandshakeReqView<'static> {
    ::protobuf::__internal::runtime::MessageViewInner::default().into()
  }
}

impl<'msg> From<::protobuf::__internal::runtime::MessageViewInner<'msg, StartClientHandshakeReq>> for StartClientHandshakeReqView<'msg> {
  fn from(inner: ::protobuf::__internal::runtime::MessageViewInner<'msg, StartClientHandshakeReq>) -> Self {
    Self { inner }
  }
}

#[allow(dead_code)]
impl<'msg> StartClientHandshakeReqView<'msg> {

  pub fn to_owned(&self) -> StartClientHandshakeReq {
    ::protobuf::IntoProxied::into_proxied(*self, ::protobuf::__internal::Private)
  }

  // handshake_security_protocol: optional enum grpc.gcp.HandshakeProtocol
  pub fn handshake_security_protocol(self) -> super::grpc_gcp_handshaker_proto::HandshakeProtocol {
    unsafe {
      // TODO: b/361751487: This .into() and .try_into() is only
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      // perfectly (and do an unchecked conversion for
      // i32->enum types, since even for closed enums we trust
      // upb to only return one of the named values).
      self.inner.ptr().get_i32_at_index(
        0, (super::grpc_gcp_handshaker_proto::HandshakeProtocol::Unspecified).into()
      ).try_into().unwrap()
    }
  }

  // application_protocols: repeated string
  pub fn application_protocols(self) -> ::protobuf::RepeatedView<'msg, ::protobuf::ProtoString> {
    unsafe {
      self.inner.ptr().get_array_at_index(
        1
      )
    }.map_or_else(
        ::protobuf::__internal::runtime::empty_array::<::protobuf::ProtoString>,
        |raw| unsafe {
          ::protobuf::RepeatedView::from_raw(::protobuf::__internal::Private, raw)
        }
      )
  }

  // record_protocols: repeated string
  pub fn record_protocols(self) -> ::protobuf::RepeatedView<'msg, ::protobuf::ProtoString> {
    unsafe {
      self.inner.ptr().get_array_at_index(
        2
      )
    }.map_or_else(
        ::protobuf::__internal::runtime::empty_array::<::protobuf::ProtoString>,
        |raw| unsafe {
          ::protobuf::RepeatedView::from_raw(::protobuf::__internal::Private, raw)
        }
      )
  }

  // target_identities: repeated message grpc.gcp.Identity
  pub fn target_identities(self) -> ::protobuf::RepeatedView<'msg, super::grpc_gcp_handshaker_proto::Identity> {
    unsafe {
      self.inner.ptr().get_array_at_index(
        3
      )
    }.map_or_else(
        ::protobuf::__internal::runtime::empty_array::<super::grpc_gcp_handshaker_proto::Identity>,
        |raw| unsafe {
          ::protobuf::RepeatedView::from_raw(::protobuf::__internal::Private, raw)
        }
      )
  }

  // local_identity: optional message grpc.gcp.Identity
  pub fn has_local_identity(self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(4)
    }
  }
  pub fn local_identity_opt(self) -> ::std::option::Option<super::grpc_gcp_handshaker_proto::IdentityView<'msg>> {
    self.has_local_identity().then(|| self.local_identity())
  }
  pub fn local_identity(self) -> super::grpc_gcp_handshaker_proto::IdentityView<'msg> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(4)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(super::grpc_gcp_handshaker_proto::IdentityView::default())
  }

  // local_endpoint: optional message grpc.gcp.Endpoint
  pub fn has_local_endpoint(self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(5)
    }
  }
  pub fn local_endpoint_opt(self) -> ::std::option::Option<super::grpc_gcp_handshaker_proto::EndpointView<'msg>> {
    self.has_local_endpoint().then(|| self.local_endpoint())
  }
  pub fn local_endpoint(self) -> super::grpc_gcp_handshaker_proto::EndpointView<'msg> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(5)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(super::grpc_gcp_handshaker_proto::EndpointView::default())
  }

  // remote_endpoint: optional message grpc.gcp.Endpoint
  pub fn has_remote_endpoint(self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(6)
    }
  }
  pub fn remote_endpoint_opt(self) -> ::std::option::Option<super::grpc_gcp_handshaker_proto::EndpointView<'msg>> {
    self.has_remote_endpoint().then(|| self.remote_endpoint())
  }
  pub fn remote_endpoint(self) -> super::grpc_gcp_handshaker_proto::EndpointView<'msg> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(6)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(super::grpc_gcp_handshaker_proto::EndpointView::default())
  }

  // target_name: optional string
  pub fn target_name(self) -> ::protobuf::View<'msg, ::protobuf::ProtoString> {
    let str_view = unsafe {
      self.inner.ptr().get_string_at_index(
        7, (b"").into()
      )
    };
    ::protobuf::ProtoStr::from_utf8_unchecked(unsafe { str_view.as_ref() })
  }

  // rpc_versions: optional message grpc.gcp.RpcProtocolVersions
  pub fn has_rpc_versions(self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(8)
    }
  }
  pub fn rpc_versions_opt(self) -> ::std::option::Option<super::grpc_gcp_transport_security_common_proto::RpcProtocolVersionsView<'msg>> {
    self.has_rpc_versions().then(|| self.rpc_versions())
  }
  pub fn rpc_versions(self) -> super::grpc_gcp_transport_security_common_proto::RpcProtocolVersionsView<'msg> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(8)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(super::grpc_gcp_transport_security_common_proto::RpcProtocolVersionsView::default())
  }

  // max_frame_size: optional uint32
  pub fn max_frame_size(self) -> u32 {
    unsafe {
      // TODO: b/361751487: This .into() and .try_into() is only
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      // perfectly (and do an unchecked conversion for
      // i32->enum types, since even for closed enums we trust
      // upb to only return one of the named values).
      self.inner.ptr().get_u32_at_index(
        9, (0u32).into()
      ).try_into().unwrap()
    }
  }

  // access_token: optional string
  pub fn access_token(self) -> ::protobuf::View<'msg, ::protobuf::ProtoString> {
    let str_view = unsafe {
      self.inner.ptr().get_string_at_index(
        10, (b"").into()
      )
    };
    ::protobuf::ProtoStr::from_utf8_unchecked(unsafe { str_view.as_ref() })
  }

  // transport_protocol_preferences: optional message grpc.gcp.TransportProtocolPreferences
  pub fn has_transport_protocol_preferences(self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(11)
    }
  }
  pub fn transport_protocol_preferences_opt(self) -> ::std::option::Option<super::grpc_gcp_transport_security_common_proto::TransportProtocolPreferencesView<'msg>> {
    self.has_transport_protocol_preferences().then(|| self.transport_protocol_preferences())
  }
  pub fn transport_protocol_preferences(self) -> super::grpc_gcp_transport_security_common_proto::TransportProtocolPreferencesView<'msg> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(11)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(super::grpc_gcp_transport_security_common_proto::TransportProtocolPreferencesView::default())
  }

}

// SAFETY:
// - `StartClientHandshakeReqView` is `Sync` because it does not support mutation.
unsafe impl ::std::marker::Sync for StartClientHandshakeReqView<'_> {}

// SAFETY:
// - `StartClientHandshakeReqView` is `Send` because while its alive a `StartClientHandshakeReqMut` cannot.
// - `StartClientHandshakeReqView` does not use thread-local data.
unsafe impl ::std::marker::Send for StartClientHandshakeReqView<'_> {}

impl<'msg> ::protobuf::AsView for StartClientHandshakeReqView<'msg> {
  type Proxied = StartClientHandshakeReq;
  fn as_view(&self) -> ::protobuf::View<'msg, StartClientHandshakeReq> {
    *self
  }
}

impl<'msg> ::protobuf::IntoView<'msg> for StartClientHandshakeReqView<'msg> {
  fn into_view<'shorter>(self) -> StartClientHandshakeReqView<'shorter>
  where
      'msg: 'shorter {
    self
  }
}

impl<'msg> ::protobuf::IntoProxied<StartClientHandshakeReq> for StartClientHandshakeReqView<'msg> {
  fn into_proxied(self, _private: ::protobuf::__internal::Private) -> StartClientHandshakeReq {
    let mut dst = StartClientHandshakeReq::new();
    assert!(unsafe {
      dst.inner.ptr_mut().deep_copy(self.inner.ptr(), dst.inner.arena())
    });
    dst
  }
}

impl<'msg> ::protobuf::IntoProxied<StartClientHandshakeReq> for StartClientHandshakeReqMut<'msg> {
  fn into_proxied(self, _private: ::protobuf::__internal::Private) -> StartClientHandshakeReq {
    ::protobuf::IntoProxied::into_proxied(::protobuf::IntoView::into_view(self), _private)
  }
}

impl ::protobuf::__internal::EntityType for StartClientHandshakeReq {
    type Tag = ::protobuf::__internal::entity_tag::MessageTag;
}

impl<'msg> ::protobuf::__internal::EntityType for StartClientHandshakeReqView<'msg> {
    type Tag = ::protobuf::__internal::entity_tag::ViewProxyTag;
}

impl<'msg> ::protobuf::__internal::EntityType for StartClientHandshakeReqMut<'msg> {
    type Tag = ::protobuf::__internal::entity_tag::MutProxyTag;
}

#[allow(dead_code)]
#[allow(non_camel_case_types)]
pub struct StartClientHandshakeReqMut<'msg> {
  inner: ::protobuf::__internal::runtime::MessageMutInner<'msg, StartClientHandshakeReq>,
}

impl<'msg> ::protobuf::__internal::SealedInternal for StartClientHandshakeReqMut<'msg> {}

impl<'msg> ::protobuf::MessageMut<'msg> for StartClientHandshakeReqMut<'msg> {
  type Message = StartClientHandshakeReq;
}

impl ::std::fmt::Debug for StartClientHandshakeReqMut<'_> {
  fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
    write!(f, "{}", ::protobuf::__internal::runtime::debug_string(self))
  }
}

impl<'msg> From<::protobuf::__internal::runtime::MessageMutInner<'msg, StartClientHandshakeReq>> for StartClientHandshakeReqMut<'msg> {
  fn from(inner: ::protobuf::__internal::runtime::MessageMutInner<'msg, StartClientHandshakeReq>) -> Self {
    Self { inner }
  }
}

#[allow(dead_code)]
impl<'msg> StartClientHandshakeReqMut<'msg> {

  #[doc(hidden)]
  pub fn as_message_mut_inner(&mut self, _private: ::protobuf::__internal::Private)
    -> ::protobuf::__internal::runtime::MessageMutInner<'msg, StartClientHandshakeReq> {
    self.inner.reborrow()
  }

  pub fn to_owned(&self) -> StartClientHandshakeReq {
    ::protobuf::AsView::as_view(self).to_owned()
  }

  // handshake_security_protocol: optional enum grpc.gcp.HandshakeProtocol
  pub fn handshake_security_protocol(&self) -> super::grpc_gcp_handshaker_proto::HandshakeProtocol {
    unsafe {
      // TODO: b/361751487: This .into() and .try_into() is only
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      // perfectly (and do an unchecked conversion for
      // i32->enum types, since even for closed enums we trust
      // upb to only return one of the named values).
      self.inner.ptr().get_i32_at_index(
        0, (super::grpc_gcp_handshaker_proto::HandshakeProtocol::Unspecified).into()
      ).try_into().unwrap()
    }
  }
  pub fn set_handshake_security_protocol(&mut self, val: super::grpc_gcp_handshaker_proto::HandshakeProtocol) {
    unsafe {
      // TODO: b/361751487: This .into() is only here
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      //perfectly.
      self.inner.ptr_mut().set_base_field_i32_at_index(
        0, val.into()
      )
    }
  }

  // application_protocols: repeated string
  pub fn application_protocols(&self) -> ::protobuf::RepeatedView<'_, ::protobuf::ProtoString> {
    unsafe {
      self.inner.ptr().get_array_at_index(
        1
      )
    }.map_or_else(
        ::protobuf::__internal::runtime::empty_array::<::protobuf::ProtoString>,
        |raw| unsafe {
          ::protobuf::RepeatedView::from_raw(::protobuf::__internal::Private, raw)
        }
      )
  }
  pub fn application_protocols_mut(&mut self) -> ::protobuf::RepeatedMut<'_, ::protobuf::ProtoString> {
    unsafe {
      let raw_array = self.inner.ptr_mut().get_or_create_mutable_array_at_index(
        1,
        self.inner.arena()
      ).expect("alloc should not fail");
      ::protobuf::RepeatedMut::from_inner(
        ::protobuf::__internal::Private,
        ::protobuf::__internal::runtime::InnerRepeatedMut::new(
          raw_array, self.inner.arena(),
        ),
      )
    }
  }
  pub fn set_application_protocols(&mut self, src: impl ::protobuf::IntoProxied<::protobuf::Repeated<::protobuf::ProtoString>>) {
    unsafe {
      ::protobuf::__internal::runtime::message_set_repeated_field(
        ::protobuf::AsMut::as_mut(self).inner,
        1,
        src);
    }
  }

  // record_protocols: repeated string
  pub fn record_protocols(&self) -> ::protobuf::RepeatedView<'_, ::protobuf::ProtoString> {
    unsafe {
      self.inner.ptr().get_array_at_index(
        2
      )
    }.map_or_else(
        ::protobuf::__internal::runtime::empty_array::<::protobuf::ProtoString>,
        |raw| unsafe {
          ::protobuf::RepeatedView::from_raw(::protobuf::__internal::Private, raw)
        }
      )
  }
  pub fn record_protocols_mut(&mut self) -> ::protobuf::RepeatedMut<'_, ::protobuf::ProtoString> {
    unsafe {
      let raw_array = self.inner.ptr_mut().get_or_create_mutable_array_at_index(
        2,
        self.inner.arena()
      ).expect("alloc should not fail");
      ::protobuf::RepeatedMut::from_inner(
        ::protobuf::__internal::Private,
        ::protobuf::__internal::runtime::InnerRepeatedMut::new(
          raw_array, self.inner.arena(),
        ),
      )
    }
  }
  pub fn set_record_protocols(&mut self, src: impl ::protobuf::IntoProxied<::protobuf::Repeated<::protobuf::ProtoString>>) {
    unsafe {
      ::protobuf::__internal::runtime::message_set_repeated_field(
        ::protobuf::AsMut::as_mut(self).inner,
        2,
        src);
    }
  }

  // target_identities: repeated message grpc.gcp.Identity
  pub fn target_identities(&self) -> ::protobuf::RepeatedView<'_, super::grpc_gcp_handshaker_proto::Identity> {
    unsafe {
      self.inner.ptr().get_array_at_index(
        3
      )
    }.map_or_else(
        ::protobuf::__internal::runtime::empty_array::<super::grpc_gcp_handshaker_proto::Identity>,
        |raw| unsafe {
          ::protobuf::RepeatedView::from_raw(::protobuf::__internal::Private, raw)
        }
      )
  }
  pub fn target_identities_mut(&mut self) -> ::protobuf::RepeatedMut<'_, super::grpc_gcp_handshaker_proto::Identity> {
    unsafe {
      let raw_array = self.inner.ptr_mut().get_or_create_mutable_array_at_index(
        3,
        self.inner.arena()
      ).expect("alloc should not fail");
      ::protobuf::RepeatedMut::from_inner(
        ::protobuf::__internal::Private,
        ::protobuf::__internal::runtime::InnerRepeatedMut::new(
          raw_array, self.inner.arena(),
        ),
      )
    }
  }
  pub fn set_target_identities(&mut self, src: impl ::protobuf::IntoProxied<::protobuf::Repeated<super::grpc_gcp_handshaker_proto::Identity>>) {
    unsafe {
      ::protobuf::__internal::runtime::message_set_repeated_field(
        ::protobuf::AsMut::as_mut(self).inner,
        3,
        src);
    }
  }

  // local_identity: optional message grpc.gcp.Identity
  pub fn has_local_identity(&self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(4)
    }
  }
  pub fn clear_local_identity(&mut self) {
    unsafe {
      self.inner.ptr().clear_field_at_index(
        4
      );
    }
  }
  pub fn local_identity_opt(&self) -> ::std::option::Option<super::grpc_gcp_handshaker_proto::IdentityView<'_>> {
    self.has_local_identity().then(|| self.local_identity())
  }
  pub fn local_identity(&self) -> super::grpc_gcp_handshaker_proto::IdentityView<'_> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(4)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(super::grpc_gcp_handshaker_proto::IdentityView::default())
  }
  pub fn local_identity_mut(&mut self) -> super::grpc_gcp_handshaker_proto::IdentityMut<'_> {
     let ptr = unsafe {
       self.inner.ptr_mut().get_or_create_mutable_message_at_index(
         4, self.inner.arena()
       ).unwrap()
     };
     ::protobuf::__internal::runtime::MessageMutInner::from_parent(
         self.as_message_mut_inner(::protobuf::__internal::Private),
         ptr
     ).into()
  }
  pub fn set_local_identity(&mut self,
    val: impl ::protobuf::IntoProxied<super::grpc_gcp_handshaker_proto::Identity>) {

    unsafe {
      ::protobuf::__internal::runtime::message_set_sub_message(
        ::protobuf::AsMut::as_mut(self).inner,
        4,
        val
      );
    }
  }

  // local_endpoint: optional message grpc.gcp.Endpoint
  pub fn has_local_endpoint(&self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(5)
    }
  }
  pub fn clear_local_endpoint(&mut self) {
    unsafe {
      self.inner.ptr().clear_field_at_index(
        5
      );
    }
  }
  pub fn local_endpoint_opt(&self) -> ::std::option::Option<super::grpc_gcp_handshaker_proto::EndpointView<'_>> {
    self.has_local_endpoint().then(|| self.local_endpoint())
  }
  pub fn local_endpoint(&self) -> super::grpc_gcp_handshaker_proto::EndpointView<'_> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(5)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(super::grpc_gcp_handshaker_proto::EndpointView::default())
  }
  pub fn local_endpoint_mut(&mut self) -> super::grpc_gcp_handshaker_proto::EndpointMut<'_> {
     let ptr = unsafe {
       self.inner.ptr_mut().get_or_create_mutable_message_at_index(
         5, self.inner.arena()
       ).unwrap()
     };
     ::protobuf::__internal::runtime::MessageMutInner::from_parent(
         self.as_message_mut_inner(::protobuf::__internal::Private),
         ptr
     ).into()
  }
  pub fn set_local_endpoint(&mut self,
    val: impl ::protobuf::IntoProxied<super::grpc_gcp_handshaker_proto::Endpoint>) {

    unsafe {
      ::protobuf::__internal::runtime::message_set_sub_message(
        ::protobuf::AsMut::as_mut(self).inner,
        5,
        val
      );
    }
  }

  // remote_endpoint: optional message grpc.gcp.Endpoint
  pub fn has_remote_endpoint(&self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(6)
    }
  }
  pub fn clear_remote_endpoint(&mut self) {
    unsafe {
      self.inner.ptr().clear_field_at_index(
        6
      );
    }
  }
  pub fn remote_endpoint_opt(&self) -> ::std::option::Option<super::grpc_gcp_handshaker_proto::EndpointView<'_>> {
    self.has_remote_endpoint().then(|| self.remote_endpoint())
  }
  pub fn remote_endpoint(&self) -> super::grpc_gcp_handshaker_proto::EndpointView<'_> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(6)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(super::grpc_gcp_handshaker_proto::EndpointView::default())
  }
  pub fn remote_endpoint_mut(&mut self) -> super::grpc_gcp_handshaker_proto::EndpointMut<'_> {
     let ptr = unsafe {
       self.inner.ptr_mut().get_or_create_mutable_message_at_index(
         6, self.inner.arena()
       ).unwrap()
     };
     ::protobuf::__internal::runtime::MessageMutInner::from_parent(
         self.as_message_mut_inner(::protobuf::__internal::Private),
         ptr
     ).into()
  }
  pub fn set_remote_endpoint(&mut self,
    val: impl ::protobuf::IntoProxied<super::grpc_gcp_handshaker_proto::Endpoint>) {

    unsafe {
      ::protobuf::__internal::runtime::message_set_sub_message(
        ::protobuf::AsMut::as_mut(self).inner,
        6,
        val
      );
    }
  }

  // target_name: optional string
  pub fn target_name(&self) -> ::protobuf::View<'_, ::protobuf::ProtoString> {
    let str_view = unsafe {
      self.inner.ptr().get_string_at_index(
        7, (b"").into()
      )
    };
    ::protobuf::ProtoStr::from_utf8_unchecked(unsafe { str_view.as_ref() })
  }
  pub fn set_target_name(&mut self, val: impl ::protobuf::IntoProxied<::protobuf::ProtoString>) {
    unsafe {
      ::protobuf::__internal::runtime::message_set_string_field(
        ::protobuf::AsMut::as_mut(self).inner,
        7,
        val);
    }
  }

  // rpc_versions: optional message grpc.gcp.RpcProtocolVersions
  pub fn has_rpc_versions(&self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(8)
    }
  }
  pub fn clear_rpc_versions(&mut self) {
    unsafe {
      self.inner.ptr().clear_field_at_index(
        8
      );
    }
  }
  pub fn rpc_versions_opt(&self) -> ::std::option::Option<super::grpc_gcp_transport_security_common_proto::RpcProtocolVersionsView<'_>> {
    self.has_rpc_versions().then(|| self.rpc_versions())
  }
  pub fn rpc_versions(&self) -> super::grpc_gcp_transport_security_common_proto::RpcProtocolVersionsView<'_> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(8)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(super::grpc_gcp_transport_security_common_proto::RpcProtocolVersionsView::default())
  }
  pub fn rpc_versions_mut(&mut self) -> super::grpc_gcp_transport_security_common_proto::RpcProtocolVersionsMut<'_> {
     let ptr = unsafe {
       self.inner.ptr_mut().get_or_create_mutable_message_at_index(
         8, self.inner.arena()
       ).unwrap()
     };
     ::protobuf::__internal::runtime::MessageMutInner::from_parent(
         self.as_message_mut_inner(::protobuf::__internal::Private),
         ptr
     ).into()
  }
  pub fn set_rpc_versions(&mut self,
    val: impl ::protobuf::IntoProxied<super::grpc_gcp_transport_security_common_proto::RpcProtocolVersions>) {

    unsafe {
      ::protobuf::__internal::runtime::message_set_sub_message(
        ::protobuf::AsMut::as_mut(self).inner,
        8,
        val
      );
    }
  }

  // max_frame_size: optional uint32
  pub fn max_frame_size(&self) -> u32 {
    unsafe {
      // TODO: b/361751487: This .into() and .try_into() is only
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      // perfectly (and do an unchecked conversion for
      // i32->enum types, since even for closed enums we trust
      // upb to only return one of the named values).
      self.inner.ptr().get_u32_at_index(
        9, (0u32).into()
      ).try_into().unwrap()
    }
  }
  pub fn set_max_frame_size(&mut self, val: u32) {
    unsafe {
      // TODO: b/361751487: This .into() is only here
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      //perfectly.
      self.inner.ptr_mut().set_base_field_u32_at_index(
        9, val.into()
      )
    }
  }

  // access_token: optional string
  pub fn access_token(&self) -> ::protobuf::View<'_, ::protobuf::ProtoString> {
    let str_view = unsafe {
      self.inner.ptr().get_string_at_index(
        10, (b"").into()
      )
    };
    ::protobuf::ProtoStr::from_utf8_unchecked(unsafe { str_view.as_ref() })
  }
  pub fn set_access_token(&mut self, val: impl ::protobuf::IntoProxied<::protobuf::ProtoString>) {
    unsafe {
      ::protobuf::__internal::runtime::message_set_string_field(
        ::protobuf::AsMut::as_mut(self).inner,
        10,
        val);
    }
  }

  // transport_protocol_preferences: optional message grpc.gcp.TransportProtocolPreferences
  pub fn has_transport_protocol_preferences(&self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(11)
    }
  }
  pub fn clear_transport_protocol_preferences(&mut self) {
    unsafe {
      self.inner.ptr().clear_field_at_index(
        11
      );
    }
  }
  pub fn transport_protocol_preferences_opt(&self) -> ::std::option::Option<super::grpc_gcp_transport_security_common_proto::TransportProtocolPreferencesView<'_>> {
    self.has_transport_protocol_preferences().then(|| self.transport_protocol_preferences())
  }
  pub fn transport_protocol_preferences(&self) -> super::grpc_gcp_transport_security_common_proto::TransportProtocolPreferencesView<'_> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(11)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(super::grpc_gcp_transport_security_common_proto::TransportProtocolPreferencesView::default())
  }
  pub fn transport_protocol_preferences_mut(&mut self) -> super::grpc_gcp_transport_security_common_proto::TransportProtocolPreferencesMut<'_> {
     let ptr = unsafe {
       self.inner.ptr_mut().get_or_create_mutable_message_at_index(
         11, self.inner.arena()
       ).unwrap()
     };
     ::protobuf::__internal::runtime::MessageMutInner::from_parent(
         self.as_message_mut_inner(::protobuf::__internal::Private),
         ptr
     ).into()
  }
  pub fn set_transport_protocol_preferences(&mut self,
    val: impl ::protobuf::IntoProxied<super::grpc_gcp_transport_security_common_proto::TransportProtocolPreferences>) {

    unsafe {
      ::protobuf::__internal::runtime::message_set_sub_message(
        ::protobuf::AsMut::as_mut(self).inner,
        11,
        val
      );
    }
  }

}

// SAFETY:
// - `StartClientHandshakeReqMut` does not perform any shared mutation.
unsafe impl ::std::marker::Send for StartClientHandshakeReqMut<'_> {}

// SAFETY:
// - `StartClientHandshakeReqMut` does not perform any shared mutation.
unsafe impl ::std::marker::Sync for StartClientHandshakeReqMut<'_> {}

impl<'msg> ::protobuf::AsView for StartClientHandshakeReqMut<'msg> {
  type Proxied = StartClientHandshakeReq;
  fn as_view(&self) -> ::protobuf::View<'_, StartClientHandshakeReq> {
    self.inner.as_view().into()
  }
}

impl<'msg> ::protobuf::IntoView<'msg> for StartClientHandshakeReqMut<'msg> {
  fn into_view<'shorter>(self) -> ::protobuf::View<'shorter, StartClientHandshakeReq>
  where
      'msg: 'shorter {
    self.inner.as_view().into()
  }
}

impl<'msg> ::protobuf::AsMut for StartClientHandshakeReqMut<'msg> {
  type MutProxied = StartClientHandshakeReq;
  fn as_mut(&mut self) -> StartClientHandshakeReqMut<'msg> {
    self.inner.reborrow().into()
  }
}

impl<'msg> ::protobuf::IntoMut<'msg> for StartClientHandshakeReqMut<'msg> {
  fn into_mut<'shorter>(self) -> StartClientHandshakeReqMut<'shorter>
  where
      'msg: 'shorter {
    self
  }
}

#[allow(dead_code)]
impl StartClientHandshakeReq {
  pub fn new() -> Self {
    Self { inner: ::protobuf::__internal::runtime::OwnedMessageInner::<Self>::new() }
  }


  #[doc(hidden)]
  pub fn as_message_mut_inner(&mut self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessageMutInner<'_, StartClientHandshakeReq> {
    ::protobuf::__internal::runtime::MessageMutInner::mut_of_owned(&mut self.inner)
  }

  pub fn as_view(&self) -> StartClientHandshakeReqView<'_> {
    ::protobuf::__internal::runtime::MessageViewInner::view_of_owned(&self.inner).into()
  }

  pub fn as_mut(&mut self) -> StartClientHandshakeReqMut<'_> {
    ::protobuf::__internal::runtime::MessageMutInner::mut_of_owned(&mut self.inner).into()
  }

  // handshake_security_protocol: optional enum grpc.gcp.HandshakeProtocol
  pub fn handshake_security_protocol(&self) -> super::grpc_gcp_handshaker_proto::HandshakeProtocol {
    unsafe {
      // TODO: b/361751487: This .into() and .try_into() is only
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      // perfectly (and do an unchecked conversion for
      // i32->enum types, since even for closed enums we trust
      // upb to only return one of the named values).
      self.inner.ptr().get_i32_at_index(
        0, (super::grpc_gcp_handshaker_proto::HandshakeProtocol::Unspecified).into()
      ).try_into().unwrap()
    }
  }
  pub fn set_handshake_security_protocol(&mut self, val: super::grpc_gcp_handshaker_proto::HandshakeProtocol) {
    unsafe {
      // TODO: b/361751487: This .into() is only here
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      //perfectly.
      self.inner.ptr_mut().set_base_field_i32_at_index(
        0, val.into()
      )
    }
  }

  // application_protocols: repeated string
  pub fn application_protocols(&self) -> ::protobuf::RepeatedView<'_, ::protobuf::ProtoString> {
    unsafe {
      self.inner.ptr().get_array_at_index(
        1
      )
    }.map_or_else(
        ::protobuf::__internal::runtime::empty_array::<::protobuf::ProtoString>,
        |raw| unsafe {
          ::protobuf::RepeatedView::from_raw(::protobuf::__internal::Private, raw)
        }
      )
  }
  pub fn application_protocols_mut(&mut self) -> ::protobuf::RepeatedMut<'_, ::protobuf::ProtoString> {
    unsafe {
      let raw_array = self.inner.ptr_mut().get_or_create_mutable_array_at_index(
        1,
        self.inner.arena()
      ).expect("alloc should not fail");
      ::protobuf::RepeatedMut::from_inner(
        ::protobuf::__internal::Private,
        ::protobuf::__internal::runtime::InnerRepeatedMut::new(
          raw_array, self.inner.arena(),
        ),
      )
    }
  }
  pub fn set_application_protocols(&mut self, src: impl ::protobuf::IntoProxied<::protobuf::Repeated<::protobuf::ProtoString>>) {
    unsafe {
      ::protobuf::__internal::runtime::message_set_repeated_field(
        ::protobuf::AsMut::as_mut(self).inner,
        1,
        src);
    }
  }

  // record_protocols: repeated string
  pub fn record_protocols(&self) -> ::protobuf::RepeatedView<'_, ::protobuf::ProtoString> {
    unsafe {
      self.inner.ptr().get_array_at_index(
        2
      )
    }.map_or_else(
        ::protobuf::__internal::runtime::empty_array::<::protobuf::ProtoString>,
        |raw| unsafe {
          ::protobuf::RepeatedView::from_raw(::protobuf::__internal::Private, raw)
        }
      )
  }
  pub fn record_protocols_mut(&mut self) -> ::protobuf::RepeatedMut<'_, ::protobuf::ProtoString> {
    unsafe {
      let raw_array = self.inner.ptr_mut().get_or_create_mutable_array_at_index(
        2,
        self.inner.arena()
      ).expect("alloc should not fail");
      ::protobuf::RepeatedMut::from_inner(
        ::protobuf::__internal::Private,
        ::protobuf::__internal::runtime::InnerRepeatedMut::new(
          raw_array, self.inner.arena(),
        ),
      )
    }
  }
  pub fn set_record_protocols(&mut self, src: impl ::protobuf::IntoProxied<::protobuf::Repeated<::protobuf::ProtoString>>) {
    unsafe {
      ::protobuf::__internal::runtime::message_set_repeated_field(
        ::protobuf::AsMut::as_mut(self).inner,
        2,
        src);
    }
  }

  // target_identities: repeated message grpc.gcp.Identity
  pub fn target_identities(&self) -> ::protobuf::RepeatedView<'_, super::grpc_gcp_handshaker_proto::Identity> {
    unsafe {
      self.inner.ptr().get_array_at_index(
        3
      )
    }.map_or_else(
        ::protobuf::__internal::runtime::empty_array::<super::grpc_gcp_handshaker_proto::Identity>,
        |raw| unsafe {
          ::protobuf::RepeatedView::from_raw(::protobuf::__internal::Private, raw)
        }
      )
  }
  pub fn target_identities_mut(&mut self) -> ::protobuf::RepeatedMut<'_, super::grpc_gcp_handshaker_proto::Identity> {
    unsafe {
      let raw_array = self.inner.ptr_mut().get_or_create_mutable_array_at_index(
        3,
        self.inner.arena()
      ).expect("alloc should not fail");
      ::protobuf::RepeatedMut::from_inner(
        ::protobuf::__internal::Private,
        ::protobuf::__internal::runtime::InnerRepeatedMut::new(
          raw_array, self.inner.arena(),
        ),
      )
    }
  }
  pub fn set_target_identities(&mut self, src: impl ::protobuf::IntoProxied<::protobuf::Repeated<super::grpc_gcp_handshaker_proto::Identity>>) {
    unsafe {
      ::protobuf::__internal::runtime::message_set_repeated_field(
        ::protobuf::AsMut::as_mut(self).inner,
        3,
        src);
    }
  }

  // local_identity: optional message grpc.gcp.Identity
  pub fn has_local_identity(&self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(4)
    }
  }
  pub fn clear_local_identity(&mut self) {
    unsafe {
      self.inner.ptr().clear_field_at_index(
        4
      );
    }
  }
  pub fn local_identity_opt(&self) -> ::std::option::Option<super::grpc_gcp_handshaker_proto::IdentityView<'_>> {
    self.has_local_identity().then(|| self.local_identity())
  }
  pub fn local_identity(&self) -> super::grpc_gcp_handshaker_proto::IdentityView<'_> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(4)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(super::grpc_gcp_handshaker_proto::IdentityView::default())
  }
  pub fn local_identity_mut(&mut self) -> super::grpc_gcp_handshaker_proto::IdentityMut<'_> {
     let ptr = unsafe {
       self.inner.ptr_mut().get_or_create_mutable_message_at_index(
         4, self.inner.arena()
       ).unwrap()
     };
     ::protobuf::__internal::runtime::MessageMutInner::from_parent(
         self.as_message_mut_inner(::protobuf::__internal::Private),
         ptr
     ).into()
  }
  pub fn set_local_identity(&mut self,
    val: impl ::protobuf::IntoProxied<super::grpc_gcp_handshaker_proto::Identity>) {

    unsafe {
      ::protobuf::__internal::runtime::message_set_sub_message(
        ::protobuf::AsMut::as_mut(self).inner,
        4,
        val
      );
    }
  }

  // local_endpoint: optional message grpc.gcp.Endpoint
  pub fn has_local_endpoint(&self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(5)
    }
  }
  pub fn clear_local_endpoint(&mut self) {
    unsafe {
      self.inner.ptr().clear_field_at_index(
        5
      );
    }
  }
  pub fn local_endpoint_opt(&self) -> ::std::option::Option<super::grpc_gcp_handshaker_proto::EndpointView<'_>> {
    self.has_local_endpoint().then(|| self.local_endpoint())
  }
  pub fn local_endpoint(&self) -> super::grpc_gcp_handshaker_proto::EndpointView<'_> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(5)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(super::grpc_gcp_handshaker_proto::EndpointView::default())
  }
  pub fn local_endpoint_mut(&mut self) -> super::grpc_gcp_handshaker_proto::EndpointMut<'_> {
     let ptr = unsafe {
       self.inner.ptr_mut().get_or_create_mutable_message_at_index(
         5, self.inner.arena()
       ).unwrap()
     };
     ::protobuf::__internal::runtime::MessageMutInner::from_parent(
         self.as_message_mut_inner(::protobuf::__internal::Private),
         ptr
     ).into()
  }
  pub fn set_local_endpoint(&mut self,
    val: impl ::protobuf::IntoProxied<super::grpc_gcp_handshaker_proto::Endpoint>) {

    unsafe {
      ::protobuf::__internal::runtime::message_set_sub_message(
        ::protobuf::AsMut::as_mut(self).inner,
        5,
        val
      );
    }
  }

  // remote_endpoint: optional message grpc.gcp.Endpoint
  pub fn has_remote_endpoint(&self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(6)
    }
  }
  pub fn clear_remote_endpoint(&mut self) {
    unsafe {
      self.inner.ptr().clear_field_at_index(
        6
      );
    }
  }
  pub fn remote_endpoint_opt(&self) -> ::std::option::Option<super::grpc_gcp_handshaker_proto::EndpointView<'_>> {
    self.has_remote_endpoint().then(|| self.remote_endpoint())
  }
  pub fn remote_endpoint(&self) -> super::grpc_gcp_handshaker_proto::EndpointView<'_> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(6)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(super::grpc_gcp_handshaker_proto::EndpointView::default())
  }
  pub fn remote_endpoint_mut(&mut self) -> super::grpc_gcp_handshaker_proto::EndpointMut<'_> {
     let ptr = unsafe {
       self.inner.ptr_mut().get_or_create_mutable_message_at_index(
         6, self.inner.arena()
       ).unwrap()
     };
     ::protobuf::__internal::runtime::MessageMutInner::from_parent(
         self.as_message_mut_inner(::protobuf::__internal::Private),
         ptr
     ).into()
  }
  pub fn set_remote_endpoint(&mut self,
    val: impl ::protobuf::IntoProxied<super::grpc_gcp_handshaker_proto::Endpoint>) {

    unsafe {
      ::protobuf::__internal::runtime::message_set_sub_message(
        ::protobuf::AsMut::as_mut(self).inner,
        6,
        val
      );
    }
  }

  // target_name: optional string
  pub fn target_name(&self) -> ::protobuf::View<'_, ::protobuf::ProtoString> {
    let str_view = unsafe {
      self.inner.ptr().get_string_at_index(
        7, (b"").into()
      )
    };
    ::protobuf::ProtoStr::from_utf8_unchecked(unsafe { str_view.as_ref() })
  }
  pub fn set_target_name(&mut self, val: impl ::protobuf::IntoProxied<::protobuf::ProtoString>) {
    unsafe {
      ::protobuf::__internal::runtime::message_set_string_field(
        ::protobuf::AsMut::as_mut(self).inner,
        7,
        val);
    }
  }

  // rpc_versions: optional message grpc.gcp.RpcProtocolVersions
  pub fn has_rpc_versions(&self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(8)
    }
  }
  pub fn clear_rpc_versions(&mut self) {
    unsafe {
      self.inner.ptr().clear_field_at_index(
        8
      );
    }
  }
  pub fn rpc_versions_opt(&self) -> ::std::option::Option<super::grpc_gcp_transport_security_common_proto::RpcProtocolVersionsView<'_>> {
    self.has_rpc_versions().then(|| self.rpc_versions())
  }
  pub fn rpc_versions(&self) -> super::grpc_gcp_transport_security_common_proto::RpcProtocolVersionsView<'_> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(8)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(super::grpc_gcp_transport_security_common_proto::RpcProtocolVersionsView::default())
  }
  pub fn rpc_versions_mut(&mut self) -> super::grpc_gcp_transport_security_common_proto::RpcProtocolVersionsMut<'_> {
     let ptr = unsafe {
       self.inner.ptr_mut().get_or_create_mutable_message_at_index(
         8, self.inner.arena()
       ).unwrap()
     };
     ::protobuf::__internal::runtime::MessageMutInner::from_parent(
         self.as_message_mut_inner(::protobuf::__internal::Private),
         ptr
     ).into()
  }
  pub fn set_rpc_versions(&mut self,
    val: impl ::protobuf::IntoProxied<super::grpc_gcp_transport_security_common_proto::RpcProtocolVersions>) {

    unsafe {
      ::protobuf::__internal::runtime::message_set_sub_message(
        ::protobuf::AsMut::as_mut(self).inner,
        8,
        val
      );
    }
  }

  // max_frame_size: optional uint32
  pub fn max_frame_size(&self) -> u32 {
    unsafe {
      // TODO: b/361751487: This .into() and .try_into() is only
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      // perfectly (and do an unchecked conversion for
      // i32->enum types, since even for closed enums we trust
      // upb to only return one of the named values).
      self.inner.ptr().get_u32_at_index(
        9, (0u32).into()
      ).try_into().unwrap()
    }
  }
  pub fn set_max_frame_size(&mut self, val: u32) {
    unsafe {
      // TODO: b/361751487: This .into() is only here
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      //perfectly.
      self.inner.ptr_mut().set_base_field_u32_at_index(
        9, val.into()
      )
    }
  }

  // access_token: optional string
  pub fn access_token(&self) -> ::protobuf::View<'_, ::protobuf::ProtoString> {
    let str_view = unsafe {
      self.inner.ptr().get_string_at_index(
        10, (b"").into()
      )
    };
    ::protobuf::ProtoStr::from_utf8_unchecked(unsafe { str_view.as_ref() })
  }
  pub fn set_access_token(&mut self, val: impl ::protobuf::IntoProxied<::protobuf::ProtoString>) {
    unsafe {
      ::protobuf::__internal::runtime::message_set_string_field(
        ::protobuf::AsMut::as_mut(self).inner,
        10,
        val);
    }
  }

  // transport_protocol_preferences: optional message grpc.gcp.TransportProtocolPreferences
  pub fn has_transport_protocol_preferences(&self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(11)
    }
  }
  pub fn clear_transport_protocol_preferences(&mut self) {
    unsafe {
      self.inner.ptr().clear_field_at_index(
        11
      );
    }
  }
  pub fn transport_protocol_preferences_opt(&self) -> ::std::option::Option<super::grpc_gcp_transport_security_common_proto::TransportProtocolPreferencesView<'_>> {
    self.has_transport_protocol_preferences().then(|| self.transport_protocol_preferences())
  }
  pub fn transport_protocol_preferences(&self) -> super::grpc_gcp_transport_security_common_proto::TransportProtocolPreferencesView<'_> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(11)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(super::grpc_gcp_transport_security_common_proto::TransportProtocolPreferencesView::default())
  }
  pub fn transport_protocol_preferences_mut(&mut self) -> super::grpc_gcp_transport_security_common_proto::TransportProtocolPreferencesMut<'_> {
     let ptr = unsafe {
       self.inner.ptr_mut().get_or_create_mutable_message_at_index(
         11, self.inner.arena()
       ).unwrap()
     };
     ::protobuf::__internal::runtime::MessageMutInner::from_parent(
         self.as_message_mut_inner(::protobuf::__internal::Private),
         ptr
     ).into()
  }
  pub fn set_transport_protocol_preferences(&mut self,
    val: impl ::protobuf::IntoProxied<super::grpc_gcp_transport_security_common_proto::TransportProtocolPreferences>) {

    unsafe {
      ::protobuf::__internal::runtime::message_set_sub_message(
        ::protobuf::AsMut::as_mut(self).inner,
        11,
        val
      );
    }
  }

}  // impl StartClientHandshakeReq

impl ::std::ops::Drop for StartClientHandshakeReq {
  #[inline]
  fn drop(&mut self) {
  }
}

impl ::std::clone::Clone for StartClientHandshakeReq {
  fn clone(&self) -> Self {
    self.as_view().to_owned()
  }
}

impl ::protobuf::AsView for StartClientHandshakeReq {
  type Proxied = Self;
  fn as_view(&self) -> StartClientHandshakeReqView<'_> {
    self.as_view()
  }
}

impl ::protobuf::AsMut for StartClientHandshakeReq {
  type MutProxied = Self;
  fn as_mut(&mut self) -> StartClientHandshakeReqMut<'_> {
    self.as_mut()
  }
}

unsafe impl ::protobuf::__internal::runtime::AssociatedMiniTable for StartClientHandshakeReq {
  fn mini_table() -> ::protobuf::__internal::runtime::MiniTablePtr {
    static ONCE_LOCK: ::std::sync::OnceLock<::protobuf::__internal::runtime::MiniTableInitPtr> =
        ::std::sync::OnceLock::new();
    unsafe {
      ONCE_LOCK.get_or_init(|| {
        super::grpc_gcp_handshaker_proto::grpc__gcp__StartClientHandshakeReq_msg_init.0 =
            ::protobuf::__internal::runtime::build_mini_table("$.PETETG3331X3)P1X3");
        ::protobuf::__internal::runtime::link_mini_table(
            super::grpc_gcp_handshaker_proto::grpc__gcp__StartClientHandshakeReq_msg_init.0, &[<super::grpc_gcp_handshaker_proto::Identity as ::protobuf::__internal::runtime::AssociatedMiniTable>::mini_table(),
            <super::grpc_gcp_handshaker_proto::Identity as ::protobuf::__internal::runtime::AssociatedMiniTable>::mini_table(),
            <super::grpc_gcp_handshaker_proto::Endpoint as ::protobuf::__internal::runtime::AssociatedMiniTable>::mini_table(),
            <super::grpc_gcp_handshaker_proto::Endpoint as ::protobuf::__internal::runtime::AssociatedMiniTable>::mini_table(),
            <super::grpc_gcp_transport_security_common_proto::RpcProtocolVersions as ::protobuf::__internal::runtime::AssociatedMiniTable>::mini_table(),
            <super::grpc_gcp_transport_security_common_proto::TransportProtocolPreferences as ::protobuf::__internal::runtime::AssociatedMiniTable>::mini_table(),
            ], &[]);
        ::protobuf::__internal::runtime::MiniTableInitPtr(super::grpc_gcp_handshaker_proto::grpc__gcp__StartClientHandshakeReq_msg_init.0)
      }).0
    }
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetArena for StartClientHandshakeReq {
  fn get_arena(&mut self, _private: ::protobuf::__internal::Private) -> &::protobuf::__internal::runtime::Arena {
    self.inner.arena()
  }
}

unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtrMut for StartClientHandshakeReq {
  type Msg = StartClientHandshakeReq;
  fn get_ptr_mut(&mut self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<StartClientHandshakeReq> {
    self.inner.ptr_mut()
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtr for StartClientHandshakeReq {
  type Msg = StartClientHandshakeReq;
  fn get_ptr(&self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<StartClientHandshakeReq> {
    self.inner.ptr()
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtrMut for StartClientHandshakeReqMut<'_> {
  type Msg = StartClientHandshakeReq;
  fn get_ptr_mut(&mut self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<StartClientHandshakeReq> {
    self.inner.ptr_mut()
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtr for StartClientHandshakeReqMut<'_> {
  type Msg = StartClientHandshakeReq;
  fn get_ptr(&self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<StartClientHandshakeReq> {
    self.inner.ptr()
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtr for StartClientHandshakeReqView<'_> {
  type Msg = StartClientHandshakeReq;
  fn get_ptr(&self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<StartClientHandshakeReq> {
    self.inner.ptr()
  }
}

unsafe impl ::protobuf::__internal::runtime::UpbGetArena for StartClientHandshakeReqMut<'_> {
  fn get_arena(&mut self, _private: ::protobuf::__internal::Private) -> &::protobuf::__internal::runtime::Arena {
    self.inner.arena()
  }
}



// This variable must not be referenced except by protobuf generated
// code.
pub(crate) static mut grpc__gcp__ServerHandshakeParameters_msg_init: ::protobuf::__internal::runtime::MiniTableInitPtr =
    ::protobuf::__internal::runtime::MiniTableInitPtr(::protobuf::__internal::runtime::MiniTablePtr::dangling());
#[allow(non_camel_case_types)]
pub struct ServerHandshakeParameters {
  inner: ::protobuf::__internal::runtime::OwnedMessageInner<ServerHandshakeParameters>
}

impl ::protobuf::Message for ServerHandshakeParameters {
  type MessageView<'msg> = ServerHandshakeParametersView<'msg>;
  type MessageMut<'msg> = ServerHandshakeParametersMut<'msg>;
}

impl ::std::default::Default for ServerHandshakeParameters {
  fn default() -> Self {
    Self::new()
  }
}

impl ::std::fmt::Debug for ServerHandshakeParameters {
  fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
    write!(f, "{}", ::protobuf::__internal::runtime::debug_string(self))
  }
}

// SAFETY:
// - `ServerHandshakeParameters` is `Sync` because it does not implement interior mutability.
//    Neither does `ServerHandshakeParametersMut`.
unsafe impl ::std::marker::Sync for ServerHandshakeParameters {}

// SAFETY:
// - `ServerHandshakeParameters` is `Send` because it uniquely owns its arena and does
//   not use thread-local data.
unsafe impl ::std::marker::Send for ServerHandshakeParameters {}

impl ::protobuf::Proxied for ServerHandshakeParameters {
  type View<'msg> = ServerHandshakeParametersView<'msg>;
}

impl ::protobuf::__internal::SealedInternal for ServerHandshakeParameters {}

impl ::protobuf::MutProxied for ServerHandshakeParameters {
  type Mut<'msg> = ServerHandshakeParametersMut<'msg>;
}

#[derive(Copy, Clone)]
#[allow(dead_code)]
pub struct ServerHandshakeParametersView<'msg> {
  inner: ::protobuf::__internal::runtime::MessageViewInner<'msg, ServerHandshakeParameters>,
}

impl<'msg> ::protobuf::__internal::SealedInternal for ServerHandshakeParametersView<'msg> {}

impl<'msg> ::protobuf::MessageView<'msg> for ServerHandshakeParametersView<'msg> {
  type Message = ServerHandshakeParameters;
}

impl ::std::fmt::Debug for ServerHandshakeParametersView<'_> {
  fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
    write!(f, "{}", ::protobuf::__internal::runtime::debug_string(self))
  }
}

impl ::std::default::Default for ServerHandshakeParametersView<'_> {
  fn default() -> ServerHandshakeParametersView<'static> {
    ::protobuf::__internal::runtime::MessageViewInner::default().into()
  }
}

impl<'msg> From<::protobuf::__internal::runtime::MessageViewInner<'msg, ServerHandshakeParameters>> for ServerHandshakeParametersView<'msg> {
  fn from(inner: ::protobuf::__internal::runtime::MessageViewInner<'msg, ServerHandshakeParameters>) -> Self {
    Self { inner }
  }
}

#[allow(dead_code)]
impl<'msg> ServerHandshakeParametersView<'msg> {

  pub fn to_owned(&self) -> ServerHandshakeParameters {
    ::protobuf::IntoProxied::into_proxied(*self, ::protobuf::__internal::Private)
  }

  // record_protocols: repeated string
  pub fn record_protocols(self) -> ::protobuf::RepeatedView<'msg, ::protobuf::ProtoString> {
    unsafe {
      self.inner.ptr().get_array_at_index(
        0
      )
    }.map_or_else(
        ::protobuf::__internal::runtime::empty_array::<::protobuf::ProtoString>,
        |raw| unsafe {
          ::protobuf::RepeatedView::from_raw(::protobuf::__internal::Private, raw)
        }
      )
  }

  // local_identities: repeated message grpc.gcp.Identity
  pub fn local_identities(self) -> ::protobuf::RepeatedView<'msg, super::grpc_gcp_handshaker_proto::Identity> {
    unsafe {
      self.inner.ptr().get_array_at_index(
        1
      )
    }.map_or_else(
        ::protobuf::__internal::runtime::empty_array::<super::grpc_gcp_handshaker_proto::Identity>,
        |raw| unsafe {
          ::protobuf::RepeatedView::from_raw(::protobuf::__internal::Private, raw)
        }
      )
  }

  // token: optional string
  pub fn has_token(self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(2)
    }
  }
  pub fn token_opt(self) -> ::std::option::Option<&'msg ::protobuf::ProtoStr> {
    self.has_token().then(|| self.token())
  }
  pub fn token(self) -> ::protobuf::View<'msg, ::protobuf::ProtoString> {
    let str_view = unsafe {
      self.inner.ptr().get_string_at_index(
        2, (b"").into()
      )
    };
    ::protobuf::ProtoStr::from_utf8_unchecked(unsafe { str_view.as_ref() })
  }

}

// SAFETY:
// - `ServerHandshakeParametersView` is `Sync` because it does not support mutation.
unsafe impl ::std::marker::Sync for ServerHandshakeParametersView<'_> {}

// SAFETY:
// - `ServerHandshakeParametersView` is `Send` because while its alive a `ServerHandshakeParametersMut` cannot.
// - `ServerHandshakeParametersView` does not use thread-local data.
unsafe impl ::std::marker::Send for ServerHandshakeParametersView<'_> {}

impl<'msg> ::protobuf::AsView for ServerHandshakeParametersView<'msg> {
  type Proxied = ServerHandshakeParameters;
  fn as_view(&self) -> ::protobuf::View<'msg, ServerHandshakeParameters> {
    *self
  }
}

impl<'msg> ::protobuf::IntoView<'msg> for ServerHandshakeParametersView<'msg> {
  fn into_view<'shorter>(self) -> ServerHandshakeParametersView<'shorter>
  where
      'msg: 'shorter {
    self
  }
}

impl<'msg> ::protobuf::IntoProxied<ServerHandshakeParameters> for ServerHandshakeParametersView<'msg> {
  fn into_proxied(self, _private: ::protobuf::__internal::Private) -> ServerHandshakeParameters {
    let mut dst = ServerHandshakeParameters::new();
    assert!(unsafe {
      dst.inner.ptr_mut().deep_copy(self.inner.ptr(), dst.inner.arena())
    });
    dst
  }
}

impl<'msg> ::protobuf::IntoProxied<ServerHandshakeParameters> for ServerHandshakeParametersMut<'msg> {
  fn into_proxied(self, _private: ::protobuf::__internal::Private) -> ServerHandshakeParameters {
    ::protobuf::IntoProxied::into_proxied(::protobuf::IntoView::into_view(self), _private)
  }
}

impl ::protobuf::__internal::EntityType for ServerHandshakeParameters {
    type Tag = ::protobuf::__internal::entity_tag::MessageTag;
}

impl<'msg> ::protobuf::__internal::EntityType for ServerHandshakeParametersView<'msg> {
    type Tag = ::protobuf::__internal::entity_tag::ViewProxyTag;
}

impl<'msg> ::protobuf::__internal::EntityType for ServerHandshakeParametersMut<'msg> {
    type Tag = ::protobuf::__internal::entity_tag::MutProxyTag;
}

#[allow(dead_code)]
#[allow(non_camel_case_types)]
pub struct ServerHandshakeParametersMut<'msg> {
  inner: ::protobuf::__internal::runtime::MessageMutInner<'msg, ServerHandshakeParameters>,
}

impl<'msg> ::protobuf::__internal::SealedInternal for ServerHandshakeParametersMut<'msg> {}

impl<'msg> ::protobuf::MessageMut<'msg> for ServerHandshakeParametersMut<'msg> {
  type Message = ServerHandshakeParameters;
}

impl ::std::fmt::Debug for ServerHandshakeParametersMut<'_> {
  fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
    write!(f, "{}", ::protobuf::__internal::runtime::debug_string(self))
  }
}

impl<'msg> From<::protobuf::__internal::runtime::MessageMutInner<'msg, ServerHandshakeParameters>> for ServerHandshakeParametersMut<'msg> {
  fn from(inner: ::protobuf::__internal::runtime::MessageMutInner<'msg, ServerHandshakeParameters>) -> Self {
    Self { inner }
  }
}

#[allow(dead_code)]
impl<'msg> ServerHandshakeParametersMut<'msg> {

  #[doc(hidden)]
  pub fn as_message_mut_inner(&mut self, _private: ::protobuf::__internal::Private)
    -> ::protobuf::__internal::runtime::MessageMutInner<'msg, ServerHandshakeParameters> {
    self.inner.reborrow()
  }

  pub fn to_owned(&self) -> ServerHandshakeParameters {
    ::protobuf::AsView::as_view(self).to_owned()
  }

  // record_protocols: repeated string
  pub fn record_protocols(&self) -> ::protobuf::RepeatedView<'_, ::protobuf::ProtoString> {
    unsafe {
      self.inner.ptr().get_array_at_index(
        0
      )
    }.map_or_else(
        ::protobuf::__internal::runtime::empty_array::<::protobuf::ProtoString>,
        |raw| unsafe {
          ::protobuf::RepeatedView::from_raw(::protobuf::__internal::Private, raw)
        }
      )
  }
  pub fn record_protocols_mut(&mut self) -> ::protobuf::RepeatedMut<'_, ::protobuf::ProtoString> {
    unsafe {
      let raw_array = self.inner.ptr_mut().get_or_create_mutable_array_at_index(
        0,
        self.inner.arena()
      ).expect("alloc should not fail");
      ::protobuf::RepeatedMut::from_inner(
        ::protobuf::__internal::Private,
        ::protobuf::__internal::runtime::InnerRepeatedMut::new(
          raw_array, self.inner.arena(),
        ),
      )
    }
  }
  pub fn set_record_protocols(&mut self, src: impl ::protobuf::IntoProxied<::protobuf::Repeated<::protobuf::ProtoString>>) {
    unsafe {
      ::protobuf::__internal::runtime::message_set_repeated_field(
        ::protobuf::AsMut::as_mut(self).inner,
        0,
        src);
    }
  }

  // local_identities: repeated message grpc.gcp.Identity
  pub fn local_identities(&self) -> ::protobuf::RepeatedView<'_, super::grpc_gcp_handshaker_proto::Identity> {
    unsafe {
      self.inner.ptr().get_array_at_index(
        1
      )
    }.map_or_else(
        ::protobuf::__internal::runtime::empty_array::<super::grpc_gcp_handshaker_proto::Identity>,
        |raw| unsafe {
          ::protobuf::RepeatedView::from_raw(::protobuf::__internal::Private, raw)
        }
      )
  }
  pub fn local_identities_mut(&mut self) -> ::protobuf::RepeatedMut<'_, super::grpc_gcp_handshaker_proto::Identity> {
    unsafe {
      let raw_array = self.inner.ptr_mut().get_or_create_mutable_array_at_index(
        1,
        self.inner.arena()
      ).expect("alloc should not fail");
      ::protobuf::RepeatedMut::from_inner(
        ::protobuf::__internal::Private,
        ::protobuf::__internal::runtime::InnerRepeatedMut::new(
          raw_array, self.inner.arena(),
        ),
      )
    }
  }
  pub fn set_local_identities(&mut self, src: impl ::protobuf::IntoProxied<::protobuf::Repeated<super::grpc_gcp_handshaker_proto::Identity>>) {
    unsafe {
      ::protobuf::__internal::runtime::message_set_repeated_field(
        ::protobuf::AsMut::as_mut(self).inner,
        1,
        src);
    }
  }

  // token: optional string
  pub fn has_token(&self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(2)
    }
  }
  pub fn clear_token(&mut self) {
    unsafe {
      self.inner.ptr().clear_field_at_index(
        2
      );
    }
  }
  pub fn token_opt(&self) -> ::std::option::Option<&'_ ::protobuf::ProtoStr> {
    self.has_token().then(|| self.token())
  }
  pub fn token(&self) -> ::protobuf::View<'_, ::protobuf::ProtoString> {
    let str_view = unsafe {
      self.inner.ptr().get_string_at_index(
        2, (b"").into()
      )
    };
    ::protobuf::ProtoStr::from_utf8_unchecked(unsafe { str_view.as_ref() })
  }
  pub fn set_token(&mut self, val: impl ::protobuf::IntoProxied<::protobuf::ProtoString>) {
    unsafe {
      ::protobuf::__internal::runtime::message_set_string_field(
        ::protobuf::AsMut::as_mut(self).inner,
        2,
        val);
    }
  }

}

// SAFETY:
// - `ServerHandshakeParametersMut` does not perform any shared mutation.
unsafe impl ::std::marker::Send for ServerHandshakeParametersMut<'_> {}

// SAFETY:
// - `ServerHandshakeParametersMut` does not perform any shared mutation.
unsafe impl ::std::marker::Sync for ServerHandshakeParametersMut<'_> {}

impl<'msg> ::protobuf::AsView for ServerHandshakeParametersMut<'msg> {
  type Proxied = ServerHandshakeParameters;
  fn as_view(&self) -> ::protobuf::View<'_, ServerHandshakeParameters> {
    self.inner.as_view().into()
  }
}

impl<'msg> ::protobuf::IntoView<'msg> for ServerHandshakeParametersMut<'msg> {
  fn into_view<'shorter>(self) -> ::protobuf::View<'shorter, ServerHandshakeParameters>
  where
      'msg: 'shorter {
    self.inner.as_view().into()
  }
}

impl<'msg> ::protobuf::AsMut for ServerHandshakeParametersMut<'msg> {
  type MutProxied = ServerHandshakeParameters;
  fn as_mut(&mut self) -> ServerHandshakeParametersMut<'msg> {
    self.inner.reborrow().into()
  }
}

impl<'msg> ::protobuf::IntoMut<'msg> for ServerHandshakeParametersMut<'msg> {
  fn into_mut<'shorter>(self) -> ServerHandshakeParametersMut<'shorter>
  where
      'msg: 'shorter {
    self
  }
}

#[allow(dead_code)]
impl ServerHandshakeParameters {
  pub fn new() -> Self {
    Self { inner: ::protobuf::__internal::runtime::OwnedMessageInner::<Self>::new() }
  }


  #[doc(hidden)]
  pub fn as_message_mut_inner(&mut self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessageMutInner<'_, ServerHandshakeParameters> {
    ::protobuf::__internal::runtime::MessageMutInner::mut_of_owned(&mut self.inner)
  }

  pub fn as_view(&self) -> ServerHandshakeParametersView<'_> {
    ::protobuf::__internal::runtime::MessageViewInner::view_of_owned(&self.inner).into()
  }

  pub fn as_mut(&mut self) -> ServerHandshakeParametersMut<'_> {
    ::protobuf::__internal::runtime::MessageMutInner::mut_of_owned(&mut self.inner).into()
  }

  // record_protocols: repeated string
  pub fn record_protocols(&self) -> ::protobuf::RepeatedView<'_, ::protobuf::ProtoString> {
    unsafe {
      self.inner.ptr().get_array_at_index(
        0
      )
    }.map_or_else(
        ::protobuf::__internal::runtime::empty_array::<::protobuf::ProtoString>,
        |raw| unsafe {
          ::protobuf::RepeatedView::from_raw(::protobuf::__internal::Private, raw)
        }
      )
  }
  pub fn record_protocols_mut(&mut self) -> ::protobuf::RepeatedMut<'_, ::protobuf::ProtoString> {
    unsafe {
      let raw_array = self.inner.ptr_mut().get_or_create_mutable_array_at_index(
        0,
        self.inner.arena()
      ).expect("alloc should not fail");
      ::protobuf::RepeatedMut::from_inner(
        ::protobuf::__internal::Private,
        ::protobuf::__internal::runtime::InnerRepeatedMut::new(
          raw_array, self.inner.arena(),
        ),
      )
    }
  }
  pub fn set_record_protocols(&mut self, src: impl ::protobuf::IntoProxied<::protobuf::Repeated<::protobuf::ProtoString>>) {
    unsafe {
      ::protobuf::__internal::runtime::message_set_repeated_field(
        ::protobuf::AsMut::as_mut(self).inner,
        0,
        src);
    }
  }

  // local_identities: repeated message grpc.gcp.Identity
  pub fn local_identities(&self) -> ::protobuf::RepeatedView<'_, super::grpc_gcp_handshaker_proto::Identity> {
    unsafe {
      self.inner.ptr().get_array_at_index(
        1
      )
    }.map_or_else(
        ::protobuf::__internal::runtime::empty_array::<super::grpc_gcp_handshaker_proto::Identity>,
        |raw| unsafe {
          ::protobuf::RepeatedView::from_raw(::protobuf::__internal::Private, raw)
        }
      )
  }
  pub fn local_identities_mut(&mut self) -> ::protobuf::RepeatedMut<'_, super::grpc_gcp_handshaker_proto::Identity> {
    unsafe {
      let raw_array = self.inner.ptr_mut().get_or_create_mutable_array_at_index(
        1,
        self.inner.arena()
      ).expect("alloc should not fail");
      ::protobuf::RepeatedMut::from_inner(
        ::protobuf::__internal::Private,
        ::protobuf::__internal::runtime::InnerRepeatedMut::new(
          raw_array, self.inner.arena(),
        ),
      )
    }
  }
  pub fn set_local_identities(&mut self, src: impl ::protobuf::IntoProxied<::protobuf::Repeated<super::grpc_gcp_handshaker_proto::Identity>>) {
    unsafe {
      ::protobuf::__internal::runtime::message_set_repeated_field(
        ::protobuf::AsMut::as_mut(self).inner,
        1,
        src);
    }
  }

  // token: optional string
  pub fn has_token(&self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(2)
    }
  }
  pub fn clear_token(&mut self) {
    unsafe {
      self.inner.ptr().clear_field_at_index(
        2
      );
    }
  }
  pub fn token_opt(&self) -> ::std::option::Option<&'_ ::protobuf::ProtoStr> {
    self.has_token().then(|| self.token())
  }
  pub fn token(&self) -> ::protobuf::View<'_, ::protobuf::ProtoString> {
    let str_view = unsafe {
      self.inner.ptr().get_string_at_index(
        2, (b"").into()
      )
    };
    ::protobuf::ProtoStr::from_utf8_unchecked(unsafe { str_view.as_ref() })
  }
  pub fn set_token(&mut self, val: impl ::protobuf::IntoProxied<::protobuf::ProtoString>) {
    unsafe {
      ::protobuf::__internal::runtime::message_set_string_field(
        ::protobuf::AsMut::as_mut(self).inner,
        2,
        val);
    }
  }

}  // impl ServerHandshakeParameters

impl ::std::ops::Drop for ServerHandshakeParameters {
  #[inline]
  fn drop(&mut self) {
  }
}

impl ::std::clone::Clone for ServerHandshakeParameters {
  fn clone(&self) -> Self {
    self.as_view().to_owned()
  }
}

impl ::protobuf::AsView for ServerHandshakeParameters {
  type Proxied = Self;
  fn as_view(&self) -> ServerHandshakeParametersView<'_> {
    self.as_view()
  }
}

impl ::protobuf::AsMut for ServerHandshakeParameters {
  type MutProxied = Self;
  fn as_mut(&mut self) -> ServerHandshakeParametersMut<'_> {
    self.as_mut()
  }
}

unsafe impl ::protobuf::__internal::runtime::AssociatedMiniTable for ServerHandshakeParameters {
  fn mini_table() -> ::protobuf::__internal::runtime::MiniTablePtr {
    static ONCE_LOCK: ::std::sync::OnceLock<::protobuf::__internal::runtime::MiniTableInitPtr> =
        ::std::sync::OnceLock::new();
    unsafe {
      ONCE_LOCK.get_or_init(|| {
        super::grpc_gcp_handshaker_proto::grpc__gcp__ServerHandshakeParameters_msg_init.0 =
            ::protobuf::__internal::runtime::build_mini_table("$ETG1T");
        ::protobuf::__internal::runtime::link_mini_table(
            super::grpc_gcp_handshaker_proto::grpc__gcp__ServerHandshakeParameters_msg_init.0, &[<super::grpc_gcp_handshaker_proto::Identity as ::protobuf::__internal::runtime::AssociatedMiniTable>::mini_table(),
            ], &[]);
        ::protobuf::__internal::runtime::MiniTableInitPtr(super::grpc_gcp_handshaker_proto::grpc__gcp__ServerHandshakeParameters_msg_init.0)
      }).0
    }
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetArena for ServerHandshakeParameters {
  fn get_arena(&mut self, _private: ::protobuf::__internal::Private) -> &::protobuf::__internal::runtime::Arena {
    self.inner.arena()
  }
}

unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtrMut for ServerHandshakeParameters {
  type Msg = ServerHandshakeParameters;
  fn get_ptr_mut(&mut self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<ServerHandshakeParameters> {
    self.inner.ptr_mut()
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtr for ServerHandshakeParameters {
  type Msg = ServerHandshakeParameters;
  fn get_ptr(&self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<ServerHandshakeParameters> {
    self.inner.ptr()
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtrMut for ServerHandshakeParametersMut<'_> {
  type Msg = ServerHandshakeParameters;
  fn get_ptr_mut(&mut self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<ServerHandshakeParameters> {
    self.inner.ptr_mut()
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtr for ServerHandshakeParametersMut<'_> {
  type Msg = ServerHandshakeParameters;
  fn get_ptr(&self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<ServerHandshakeParameters> {
    self.inner.ptr()
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtr for ServerHandshakeParametersView<'_> {
  type Msg = ServerHandshakeParameters;
  fn get_ptr(&self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<ServerHandshakeParameters> {
    self.inner.ptr()
  }
}

unsafe impl ::protobuf::__internal::runtime::UpbGetArena for ServerHandshakeParametersMut<'_> {
  fn get_arena(&mut self, _private: ::protobuf::__internal::Private) -> &::protobuf::__internal::runtime::Arena {
    self.inner.arena()
  }
}



// This variable must not be referenced except by protobuf generated
// code.
pub(crate) static mut grpc__gcp__StartServerHandshakeReq_msg_init: ::protobuf::__internal::runtime::MiniTableInitPtr =
    ::protobuf::__internal::runtime::MiniTableInitPtr(::protobuf::__internal::runtime::MiniTablePtr::dangling());
#[allow(non_camel_case_types)]
pub struct StartServerHandshakeReq {
  inner: ::protobuf::__internal::runtime::OwnedMessageInner<StartServerHandshakeReq>
}

impl ::protobuf::Message for StartServerHandshakeReq {
  type MessageView<'msg> = StartServerHandshakeReqView<'msg>;
  type MessageMut<'msg> = StartServerHandshakeReqMut<'msg>;
}

impl ::std::default::Default for StartServerHandshakeReq {
  fn default() -> Self {
    Self::new()
  }
}

impl ::std::fmt::Debug for StartServerHandshakeReq {
  fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
    write!(f, "{}", ::protobuf::__internal::runtime::debug_string(self))
  }
}

// SAFETY:
// - `StartServerHandshakeReq` is `Sync` because it does not implement interior mutability.
//    Neither does `StartServerHandshakeReqMut`.
unsafe impl ::std::marker::Sync for StartServerHandshakeReq {}

// SAFETY:
// - `StartServerHandshakeReq` is `Send` because it uniquely owns its arena and does
//   not use thread-local data.
unsafe impl ::std::marker::Send for StartServerHandshakeReq {}

impl ::protobuf::Proxied for StartServerHandshakeReq {
  type View<'msg> = StartServerHandshakeReqView<'msg>;
}

impl ::protobuf::__internal::SealedInternal for StartServerHandshakeReq {}

impl ::protobuf::MutProxied for StartServerHandshakeReq {
  type Mut<'msg> = StartServerHandshakeReqMut<'msg>;
}

#[derive(Copy, Clone)]
#[allow(dead_code)]
pub struct StartServerHandshakeReqView<'msg> {
  inner: ::protobuf::__internal::runtime::MessageViewInner<'msg, StartServerHandshakeReq>,
}

impl<'msg> ::protobuf::__internal::SealedInternal for StartServerHandshakeReqView<'msg> {}

impl<'msg> ::protobuf::MessageView<'msg> for StartServerHandshakeReqView<'msg> {
  type Message = StartServerHandshakeReq;
}

impl ::std::fmt::Debug for StartServerHandshakeReqView<'_> {
  fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
    write!(f, "{}", ::protobuf::__internal::runtime::debug_string(self))
  }
}

impl ::std::default::Default for StartServerHandshakeReqView<'_> {
  fn default() -> StartServerHandshakeReqView<'static> {
    ::protobuf::__internal::runtime::MessageViewInner::default().into()
  }
}

impl<'msg> From<::protobuf::__internal::runtime::MessageViewInner<'msg, StartServerHandshakeReq>> for StartServerHandshakeReqView<'msg> {
  fn from(inner: ::protobuf::__internal::runtime::MessageViewInner<'msg, StartServerHandshakeReq>) -> Self {
    Self { inner }
  }
}

#[allow(dead_code)]
impl<'msg> StartServerHandshakeReqView<'msg> {

  pub fn to_owned(&self) -> StartServerHandshakeReq {
    ::protobuf::IntoProxied::into_proxied(*self, ::protobuf::__internal::Private)
  }

  // application_protocols: repeated string
  pub fn application_protocols(self) -> ::protobuf::RepeatedView<'msg, ::protobuf::ProtoString> {
    unsafe {
      self.inner.ptr().get_array_at_index(
        0
      )
    }.map_or_else(
        ::protobuf::__internal::runtime::empty_array::<::protobuf::ProtoString>,
        |raw| unsafe {
          ::protobuf::RepeatedView::from_raw(::protobuf::__internal::Private, raw)
        }
      )
  }

  // handshake_parameters: repeated message grpc.gcp.StartServerHandshakeReq.HandshakeParametersEntry
  pub fn handshake_parameters(self)
    -> ::protobuf::MapView<'msg, i32, super::grpc_gcp_handshaker_proto::ServerHandshakeParameters> {
    unsafe {
      <Self as ::protobuf::__internal::runtime::UpbGetMessagePtr>::get_ptr(&self, ::protobuf::__internal::Private)
        .get_map_at_index(1)
        .map_or_else(
          ::protobuf::__internal::runtime::empty_map::<i32, super::grpc_gcp_handshaker_proto::ServerHandshakeParameters>,
          |raw| ::protobuf::MapView::from_raw(::protobuf::__internal::Private, raw)
        )
    }
  }

  // in_bytes: optional bytes
  pub fn in_bytes(self) -> ::protobuf::View<'msg, ::protobuf::ProtoBytes> {
    let str_view = unsafe {
      self.inner.ptr().get_string_at_index(
        2, (b"").into()
      )
    };
    unsafe { str_view.as_ref() }
  }

  // local_endpoint: optional message grpc.gcp.Endpoint
  pub fn has_local_endpoint(self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(3)
    }
  }
  pub fn local_endpoint_opt(self) -> ::std::option::Option<super::grpc_gcp_handshaker_proto::EndpointView<'msg>> {
    self.has_local_endpoint().then(|| self.local_endpoint())
  }
  pub fn local_endpoint(self) -> super::grpc_gcp_handshaker_proto::EndpointView<'msg> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(3)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(super::grpc_gcp_handshaker_proto::EndpointView::default())
  }

  // remote_endpoint: optional message grpc.gcp.Endpoint
  pub fn has_remote_endpoint(self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(4)
    }
  }
  pub fn remote_endpoint_opt(self) -> ::std::option::Option<super::grpc_gcp_handshaker_proto::EndpointView<'msg>> {
    self.has_remote_endpoint().then(|| self.remote_endpoint())
  }
  pub fn remote_endpoint(self) -> super::grpc_gcp_handshaker_proto::EndpointView<'msg> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(4)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(super::grpc_gcp_handshaker_proto::EndpointView::default())
  }

  // rpc_versions: optional message grpc.gcp.RpcProtocolVersions
  pub fn has_rpc_versions(self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(5)
    }
  }
  pub fn rpc_versions_opt(self) -> ::std::option::Option<super::grpc_gcp_transport_security_common_proto::RpcProtocolVersionsView<'msg>> {
    self.has_rpc_versions().then(|| self.rpc_versions())
  }
  pub fn rpc_versions(self) -> super::grpc_gcp_transport_security_common_proto::RpcProtocolVersionsView<'msg> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(5)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(super::grpc_gcp_transport_security_common_proto::RpcProtocolVersionsView::default())
  }

  // max_frame_size: optional uint32
  pub fn max_frame_size(self) -> u32 {
    unsafe {
      // TODO: b/361751487: This .into() and .try_into() is only
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      // perfectly (and do an unchecked conversion for
      // i32->enum types, since even for closed enums we trust
      // upb to only return one of the named values).
      self.inner.ptr().get_u32_at_index(
        6, (0u32).into()
      ).try_into().unwrap()
    }
  }

  // transport_protocol_preferences: optional message grpc.gcp.TransportProtocolPreferences
  pub fn has_transport_protocol_preferences(self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(7)
    }
  }
  pub fn transport_protocol_preferences_opt(self) -> ::std::option::Option<super::grpc_gcp_transport_security_common_proto::TransportProtocolPreferencesView<'msg>> {
    self.has_transport_protocol_preferences().then(|| self.transport_protocol_preferences())
  }
  pub fn transport_protocol_preferences(self) -> super::grpc_gcp_transport_security_common_proto::TransportProtocolPreferencesView<'msg> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(7)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(super::grpc_gcp_transport_security_common_proto::TransportProtocolPreferencesView::default())
  }

}

// SAFETY:
// - `StartServerHandshakeReqView` is `Sync` because it does not support mutation.
unsafe impl ::std::marker::Sync for StartServerHandshakeReqView<'_> {}

// SAFETY:
// - `StartServerHandshakeReqView` is `Send` because while its alive a `StartServerHandshakeReqMut` cannot.
// - `StartServerHandshakeReqView` does not use thread-local data.
unsafe impl ::std::marker::Send for StartServerHandshakeReqView<'_> {}

impl<'msg> ::protobuf::AsView for StartServerHandshakeReqView<'msg> {
  type Proxied = StartServerHandshakeReq;
  fn as_view(&self) -> ::protobuf::View<'msg, StartServerHandshakeReq> {
    *self
  }
}

impl<'msg> ::protobuf::IntoView<'msg> for StartServerHandshakeReqView<'msg> {
  fn into_view<'shorter>(self) -> StartServerHandshakeReqView<'shorter>
  where
      'msg: 'shorter {
    self
  }
}

impl<'msg> ::protobuf::IntoProxied<StartServerHandshakeReq> for StartServerHandshakeReqView<'msg> {
  fn into_proxied(self, _private: ::protobuf::__internal::Private) -> StartServerHandshakeReq {
    let mut dst = StartServerHandshakeReq::new();
    assert!(unsafe {
      dst.inner.ptr_mut().deep_copy(self.inner.ptr(), dst.inner.arena())
    });
    dst
  }
}

impl<'msg> ::protobuf::IntoProxied<StartServerHandshakeReq> for StartServerHandshakeReqMut<'msg> {
  fn into_proxied(self, _private: ::protobuf::__internal::Private) -> StartServerHandshakeReq {
    ::protobuf::IntoProxied::into_proxied(::protobuf::IntoView::into_view(self), _private)
  }
}

impl ::protobuf::__internal::EntityType for StartServerHandshakeReq {
    type Tag = ::protobuf::__internal::entity_tag::MessageTag;
}

impl<'msg> ::protobuf::__internal::EntityType for StartServerHandshakeReqView<'msg> {
    type Tag = ::protobuf::__internal::entity_tag::ViewProxyTag;
}

impl<'msg> ::protobuf::__internal::EntityType for StartServerHandshakeReqMut<'msg> {
    type Tag = ::protobuf::__internal::entity_tag::MutProxyTag;
}

#[allow(dead_code)]
#[allow(non_camel_case_types)]
pub struct StartServerHandshakeReqMut<'msg> {
  inner: ::protobuf::__internal::runtime::MessageMutInner<'msg, StartServerHandshakeReq>,
}

impl<'msg> ::protobuf::__internal::SealedInternal for StartServerHandshakeReqMut<'msg> {}

impl<'msg> ::protobuf::MessageMut<'msg> for StartServerHandshakeReqMut<'msg> {
  type Message = StartServerHandshakeReq;
}

impl ::std::fmt::Debug for StartServerHandshakeReqMut<'_> {
  fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
    write!(f, "{}", ::protobuf::__internal::runtime::debug_string(self))
  }
}

impl<'msg> From<::protobuf::__internal::runtime::MessageMutInner<'msg, StartServerHandshakeReq>> for StartServerHandshakeReqMut<'msg> {
  fn from(inner: ::protobuf::__internal::runtime::MessageMutInner<'msg, StartServerHandshakeReq>) -> Self {
    Self { inner }
  }
}

#[allow(dead_code)]
impl<'msg> StartServerHandshakeReqMut<'msg> {

  #[doc(hidden)]
  pub fn as_message_mut_inner(&mut self, _private: ::protobuf::__internal::Private)
    -> ::protobuf::__internal::runtime::MessageMutInner<'msg, StartServerHandshakeReq> {
    self.inner.reborrow()
  }

  pub fn to_owned(&self) -> StartServerHandshakeReq {
    ::protobuf::AsView::as_view(self).to_owned()
  }

  // application_protocols: repeated string
  pub fn application_protocols(&self) -> ::protobuf::RepeatedView<'_, ::protobuf::ProtoString> {
    unsafe {
      self.inner.ptr().get_array_at_index(
        0
      )
    }.map_or_else(
        ::protobuf::__internal::runtime::empty_array::<::protobuf::ProtoString>,
        |raw| unsafe {
          ::protobuf::RepeatedView::from_raw(::protobuf::__internal::Private, raw)
        }
      )
  }
  pub fn application_protocols_mut(&mut self) -> ::protobuf::RepeatedMut<'_, ::protobuf::ProtoString> {
    unsafe {
      let raw_array = self.inner.ptr_mut().get_or_create_mutable_array_at_index(
        0,
        self.inner.arena()
      ).expect("alloc should not fail");
      ::protobuf::RepeatedMut::from_inner(
        ::protobuf::__internal::Private,
        ::protobuf::__internal::runtime::InnerRepeatedMut::new(
          raw_array, self.inner.arena(),
        ),
      )
    }
  }
  pub fn set_application_protocols(&mut self, src: impl ::protobuf::IntoProxied<::protobuf::Repeated<::protobuf::ProtoString>>) {
    unsafe {
      ::protobuf::__internal::runtime::message_set_repeated_field(
        ::protobuf::AsMut::as_mut(self).inner,
        0,
        src);
    }
  }

  // handshake_parameters: repeated message grpc.gcp.StartServerHandshakeReq.HandshakeParametersEntry
  pub fn handshake_parameters(&self)
    -> ::protobuf::MapView<'_, i32, super::grpc_gcp_handshaker_proto::ServerHandshakeParameters> {
    unsafe {
      <Self as ::protobuf::__internal::runtime::UpbGetMessagePtr>::get_ptr(&self, ::protobuf::__internal::Private)
        .get_map_at_index(1)
        .map_or_else(
          ::protobuf::__internal::runtime::empty_map::<i32, super::grpc_gcp_handshaker_proto::ServerHandshakeParameters>,
          |raw| ::protobuf::MapView::from_raw(::protobuf::__internal::Private, raw)
        )
    }
  }
  pub fn handshake_parameters_mut(&mut self)
    -> ::protobuf::MapMut<'_, i32, super::grpc_gcp_handshaker_proto::ServerHandshakeParameters> {
    unsafe {
      let raw_map = <Self as ::protobuf::__internal::runtime::UpbGetMessagePtrMut>::get_ptr_mut(self, ::protobuf::__internal::Private)
        .get_or_create_mutable_map_at_index(
          1, self.inner.arena()).unwrap();
      let inner = ::protobuf::__internal::runtime::InnerMapMut::new(
        raw_map, self.inner.arena());
      ::protobuf::MapMut::from_inner(::protobuf::__internal::Private, inner)
    }
  }
  pub fn set_handshake_parameters(
      &mut self,
      src: impl ::protobuf::IntoProxied<::protobuf::Map<i32, super::grpc_gcp_handshaker_proto::ServerHandshakeParameters>>) {
    unsafe {
      ::protobuf::__internal::runtime::message_set_map_field(
        ::protobuf::AsMut::as_mut(self).inner,
        1,
        src);
    }
  }

  // in_bytes: optional bytes
  pub fn in_bytes(&self) -> ::protobuf::View<'_, ::protobuf::ProtoBytes> {
    let str_view = unsafe {
      self.inner.ptr().get_string_at_index(
        2, (b"").into()
      )
    };
    unsafe { str_view.as_ref() }
  }
  pub fn set_in_bytes(&mut self, val: impl ::protobuf::IntoProxied<::protobuf::ProtoBytes>) {
    unsafe {
      ::protobuf::__internal::runtime::message_set_bytes_field(
        ::protobuf::AsMut::as_mut(self).inner,
        2,
        val);
    }
  }

  // local_endpoint: optional message grpc.gcp.Endpoint
  pub fn has_local_endpoint(&self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(3)
    }
  }
  pub fn clear_local_endpoint(&mut self) {
    unsafe {
      self.inner.ptr().clear_field_at_index(
        3
      );
    }
  }
  pub fn local_endpoint_opt(&self) -> ::std::option::Option<super::grpc_gcp_handshaker_proto::EndpointView<'_>> {
    self.has_local_endpoint().then(|| self.local_endpoint())
  }
  pub fn local_endpoint(&self) -> super::grpc_gcp_handshaker_proto::EndpointView<'_> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(3)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(super::grpc_gcp_handshaker_proto::EndpointView::default())
  }
  pub fn local_endpoint_mut(&mut self) -> super::grpc_gcp_handshaker_proto::EndpointMut<'_> {
     let ptr = unsafe {
       self.inner.ptr_mut().get_or_create_mutable_message_at_index(
         3, self.inner.arena()
       ).unwrap()
     };
     ::protobuf::__internal::runtime::MessageMutInner::from_parent(
         self.as_message_mut_inner(::protobuf::__internal::Private),
         ptr
     ).into()
  }
  pub fn set_local_endpoint(&mut self,
    val: impl ::protobuf::IntoProxied<super::grpc_gcp_handshaker_proto::Endpoint>) {

    unsafe {
      ::protobuf::__internal::runtime::message_set_sub_message(
        ::protobuf::AsMut::as_mut(self).inner,
        3,
        val
      );
    }
  }

  // remote_endpoint: optional message grpc.gcp.Endpoint
  pub fn has_remote_endpoint(&self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(4)
    }
  }
  pub fn clear_remote_endpoint(&mut self) {
    unsafe {
      self.inner.ptr().clear_field_at_index(
        4
      );
    }
  }
  pub fn remote_endpoint_opt(&self) -> ::std::option::Option<super::grpc_gcp_handshaker_proto::EndpointView<'_>> {
    self.has_remote_endpoint().then(|| self.remote_endpoint())
  }
  pub fn remote_endpoint(&self) -> super::grpc_gcp_handshaker_proto::EndpointView<'_> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(4)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(super::grpc_gcp_handshaker_proto::EndpointView::default())
  }
  pub fn remote_endpoint_mut(&mut self) -> super::grpc_gcp_handshaker_proto::EndpointMut<'_> {
     let ptr = unsafe {
       self.inner.ptr_mut().get_or_create_mutable_message_at_index(
         4, self.inner.arena()
       ).unwrap()
     };
     ::protobuf::__internal::runtime::MessageMutInner::from_parent(
         self.as_message_mut_inner(::protobuf::__internal::Private),
         ptr
     ).into()
  }
  pub fn set_remote_endpoint(&mut self,
    val: impl ::protobuf::IntoProxied<super::grpc_gcp_handshaker_proto::Endpoint>) {

    unsafe {
      ::protobuf::__internal::runtime::message_set_sub_message(
        ::protobuf::AsMut::as_mut(self).inner,
        4,
        val
      );
    }
  }

  // rpc_versions: optional message grpc.gcp.RpcProtocolVersions
  pub fn has_rpc_versions(&self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(5)
    }
  }
  pub fn clear_rpc_versions(&mut self) {
    unsafe {
      self.inner.ptr().clear_field_at_index(
        5
      );
    }
  }
  pub fn rpc_versions_opt(&self) -> ::std::option::Option<super::grpc_gcp_transport_security_common_proto::RpcProtocolVersionsView<'_>> {
    self.has_rpc_versions().then(|| self.rpc_versions())
  }
  pub fn rpc_versions(&self) -> super::grpc_gcp_transport_security_common_proto::RpcProtocolVersionsView<'_> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(5)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(super::grpc_gcp_transport_security_common_proto::RpcProtocolVersionsView::default())
  }
  pub fn rpc_versions_mut(&mut self) -> super::grpc_gcp_transport_security_common_proto::RpcProtocolVersionsMut<'_> {
     let ptr = unsafe {
       self.inner.ptr_mut().get_or_create_mutable_message_at_index(
         5, self.inner.arena()
       ).unwrap()
     };
     ::protobuf::__internal::runtime::MessageMutInner::from_parent(
         self.as_message_mut_inner(::protobuf::__internal::Private),
         ptr
     ).into()
  }
  pub fn set_rpc_versions(&mut self,
    val: impl ::protobuf::IntoProxied<super::grpc_gcp_transport_security_common_proto::RpcProtocolVersions>) {

    unsafe {
      ::protobuf::__internal::runtime::message_set_sub_message(
        ::protobuf::AsMut::as_mut(self).inner,
        5,
        val
      );
    }
  }

  // max_frame_size: optional uint32
  pub fn max_frame_size(&self) -> u32 {
    unsafe {
      // TODO: b/361751487: This .into() and .try_into() is only
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      // perfectly (and do an unchecked conversion for
      // i32->enum types, since even for closed enums we trust
      // upb to only return one of the named values).
      self.inner.ptr().get_u32_at_index(
        6, (0u32).into()
      ).try_into().unwrap()
    }
  }
  pub fn set_max_frame_size(&mut self, val: u32) {
    unsafe {
      // TODO: b/361751487: This .into() is only here
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      //perfectly.
      self.inner.ptr_mut().set_base_field_u32_at_index(
        6, val.into()
      )
    }
  }

  // transport_protocol_preferences: optional message grpc.gcp.TransportProtocolPreferences
  pub fn has_transport_protocol_preferences(&self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(7)
    }
  }
  pub fn clear_transport_protocol_preferences(&mut self) {
    unsafe {
      self.inner.ptr().clear_field_at_index(
        7
      );
    }
  }
  pub fn transport_protocol_preferences_opt(&self) -> ::std::option::Option<super::grpc_gcp_transport_security_common_proto::TransportProtocolPreferencesView<'_>> {
    self.has_transport_protocol_preferences().then(|| self.transport_protocol_preferences())
  }
  pub fn transport_protocol_preferences(&self) -> super::grpc_gcp_transport_security_common_proto::TransportProtocolPreferencesView<'_> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(7)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(super::grpc_gcp_transport_security_common_proto::TransportProtocolPreferencesView::default())
  }
  pub fn transport_protocol_preferences_mut(&mut self) -> super::grpc_gcp_transport_security_common_proto::TransportProtocolPreferencesMut<'_> {
     let ptr = unsafe {
       self.inner.ptr_mut().get_or_create_mutable_message_at_index(
         7, self.inner.arena()
       ).unwrap()
     };
     ::protobuf::__internal::runtime::MessageMutInner::from_parent(
         self.as_message_mut_inner(::protobuf::__internal::Private),
         ptr
     ).into()
  }
  pub fn set_transport_protocol_preferences(&mut self,
    val: impl ::protobuf::IntoProxied<super::grpc_gcp_transport_security_common_proto::TransportProtocolPreferences>) {

    unsafe {
      ::protobuf::__internal::runtime::message_set_sub_message(
        ::protobuf::AsMut::as_mut(self).inner,
        7,
        val
      );
    }
  }

}

// SAFETY:
// - `StartServerHandshakeReqMut` does not perform any shared mutation.
unsafe impl ::std::marker::Send for StartServerHandshakeReqMut<'_> {}

// SAFETY:
// - `StartServerHandshakeReqMut` does not perform any shared mutation.
unsafe impl ::std::marker::Sync for StartServerHandshakeReqMut<'_> {}

impl<'msg> ::protobuf::AsView for StartServerHandshakeReqMut<'msg> {
  type Proxied = StartServerHandshakeReq;
  fn as_view(&self) -> ::protobuf::View<'_, StartServerHandshakeReq> {
    self.inner.as_view().into()
  }
}

impl<'msg> ::protobuf::IntoView<'msg> for StartServerHandshakeReqMut<'msg> {
  fn into_view<'shorter>(self) -> ::protobuf::View<'shorter, StartServerHandshakeReq>
  where
      'msg: 'shorter {
    self.inner.as_view().into()
  }
}

impl<'msg> ::protobuf::AsMut for StartServerHandshakeReqMut<'msg> {
  type MutProxied = StartServerHandshakeReq;
  fn as_mut(&mut self) -> StartServerHandshakeReqMut<'msg> {
    self.inner.reborrow().into()
  }
}

impl<'msg> ::protobuf::IntoMut<'msg> for StartServerHandshakeReqMut<'msg> {
  fn into_mut<'shorter>(self) -> StartServerHandshakeReqMut<'shorter>
  where
      'msg: 'shorter {
    self
  }
}

#[allow(dead_code)]
impl StartServerHandshakeReq {
  pub fn new() -> Self {
    Self { inner: ::protobuf::__internal::runtime::OwnedMessageInner::<Self>::new() }
  }


  #[doc(hidden)]
  pub fn as_message_mut_inner(&mut self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessageMutInner<'_, StartServerHandshakeReq> {
    ::protobuf::__internal::runtime::MessageMutInner::mut_of_owned(&mut self.inner)
  }

  pub fn as_view(&self) -> StartServerHandshakeReqView<'_> {
    ::protobuf::__internal::runtime::MessageViewInner::view_of_owned(&self.inner).into()
  }

  pub fn as_mut(&mut self) -> StartServerHandshakeReqMut<'_> {
    ::protobuf::__internal::runtime::MessageMutInner::mut_of_owned(&mut self.inner).into()
  }

  // application_protocols: repeated string
  pub fn application_protocols(&self) -> ::protobuf::RepeatedView<'_, ::protobuf::ProtoString> {
    unsafe {
      self.inner.ptr().get_array_at_index(
        0
      )
    }.map_or_else(
        ::protobuf::__internal::runtime::empty_array::<::protobuf::ProtoString>,
        |raw| unsafe {
          ::protobuf::RepeatedView::from_raw(::protobuf::__internal::Private, raw)
        }
      )
  }
  pub fn application_protocols_mut(&mut self) -> ::protobuf::RepeatedMut<'_, ::protobuf::ProtoString> {
    unsafe {
      let raw_array = self.inner.ptr_mut().get_or_create_mutable_array_at_index(
        0,
        self.inner.arena()
      ).expect("alloc should not fail");
      ::protobuf::RepeatedMut::from_inner(
        ::protobuf::__internal::Private,
        ::protobuf::__internal::runtime::InnerRepeatedMut::new(
          raw_array, self.inner.arena(),
        ),
      )
    }
  }
  pub fn set_application_protocols(&mut self, src: impl ::protobuf::IntoProxied<::protobuf::Repeated<::protobuf::ProtoString>>) {
    unsafe {
      ::protobuf::__internal::runtime::message_set_repeated_field(
        ::protobuf::AsMut::as_mut(self).inner,
        0,
        src);
    }
  }

  // handshake_parameters: repeated message grpc.gcp.StartServerHandshakeReq.HandshakeParametersEntry
  pub fn handshake_parameters(&self)
    -> ::protobuf::MapView<'_, i32, super::grpc_gcp_handshaker_proto::ServerHandshakeParameters> {
    unsafe {
      <Self as ::protobuf::__internal::runtime::UpbGetMessagePtr>::get_ptr(&self, ::protobuf::__internal::Private)
        .get_map_at_index(1)
        .map_or_else(
          ::protobuf::__internal::runtime::empty_map::<i32, super::grpc_gcp_handshaker_proto::ServerHandshakeParameters>,
          |raw| ::protobuf::MapView::from_raw(::protobuf::__internal::Private, raw)
        )
    }
  }
  pub fn handshake_parameters_mut(&mut self)
    -> ::protobuf::MapMut<'_, i32, super::grpc_gcp_handshaker_proto::ServerHandshakeParameters> {
    unsafe {
      let raw_map = <Self as ::protobuf::__internal::runtime::UpbGetMessagePtrMut>::get_ptr_mut(self, ::protobuf::__internal::Private)
        .get_or_create_mutable_map_at_index(
          1, self.inner.arena()).unwrap();
      let inner = ::protobuf::__internal::runtime::InnerMapMut::new(
        raw_map, self.inner.arena());
      ::protobuf::MapMut::from_inner(::protobuf::__internal::Private, inner)
    }
  }
  pub fn set_handshake_parameters(
      &mut self,
      src: impl ::protobuf::IntoProxied<::protobuf::Map<i32, super::grpc_gcp_handshaker_proto::ServerHandshakeParameters>>) {
    unsafe {
      ::protobuf::__internal::runtime::message_set_map_field(
        ::protobuf::AsMut::as_mut(self).inner,
        1,
        src);
    }
  }

  // in_bytes: optional bytes
  pub fn in_bytes(&self) -> ::protobuf::View<'_, ::protobuf::ProtoBytes> {
    let str_view = unsafe {
      self.inner.ptr().get_string_at_index(
        2, (b"").into()
      )
    };
    unsafe { str_view.as_ref() }
  }
  pub fn set_in_bytes(&mut self, val: impl ::protobuf::IntoProxied<::protobuf::ProtoBytes>) {
    unsafe {
      ::protobuf::__internal::runtime::message_set_bytes_field(
        ::protobuf::AsMut::as_mut(self).inner,
        2,
        val);
    }
  }

  // local_endpoint: optional message grpc.gcp.Endpoint
  pub fn has_local_endpoint(&self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(3)
    }
  }
  pub fn clear_local_endpoint(&mut self) {
    unsafe {
      self.inner.ptr().clear_field_at_index(
        3
      );
    }
  }
  pub fn local_endpoint_opt(&self) -> ::std::option::Option<super::grpc_gcp_handshaker_proto::EndpointView<'_>> {
    self.has_local_endpoint().then(|| self.local_endpoint())
  }
  pub fn local_endpoint(&self) -> super::grpc_gcp_handshaker_proto::EndpointView<'_> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(3)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(super::grpc_gcp_handshaker_proto::EndpointView::default())
  }
  pub fn local_endpoint_mut(&mut self) -> super::grpc_gcp_handshaker_proto::EndpointMut<'_> {
     let ptr = unsafe {
       self.inner.ptr_mut().get_or_create_mutable_message_at_index(
         3, self.inner.arena()
       ).unwrap()
     };
     ::protobuf::__internal::runtime::MessageMutInner::from_parent(
         self.as_message_mut_inner(::protobuf::__internal::Private),
         ptr
     ).into()
  }
  pub fn set_local_endpoint(&mut self,
    val: impl ::protobuf::IntoProxied<super::grpc_gcp_handshaker_proto::Endpoint>) {

    unsafe {
      ::protobuf::__internal::runtime::message_set_sub_message(
        ::protobuf::AsMut::as_mut(self).inner,
        3,
        val
      );
    }
  }

  // remote_endpoint: optional message grpc.gcp.Endpoint
  pub fn has_remote_endpoint(&self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(4)
    }
  }
  pub fn clear_remote_endpoint(&mut self) {
    unsafe {
      self.inner.ptr().clear_field_at_index(
        4
      );
    }
  }
  pub fn remote_endpoint_opt(&self) -> ::std::option::Option<super::grpc_gcp_handshaker_proto::EndpointView<'_>> {
    self.has_remote_endpoint().then(|| self.remote_endpoint())
  }
  pub fn remote_endpoint(&self) -> super::grpc_gcp_handshaker_proto::EndpointView<'_> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(4)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(super::grpc_gcp_handshaker_proto::EndpointView::default())
  }
  pub fn remote_endpoint_mut(&mut self) -> super::grpc_gcp_handshaker_proto::EndpointMut<'_> {
     let ptr = unsafe {
       self.inner.ptr_mut().get_or_create_mutable_message_at_index(
         4, self.inner.arena()
       ).unwrap()
     };
     ::protobuf::__internal::runtime::MessageMutInner::from_parent(
         self.as_message_mut_inner(::protobuf::__internal::Private),
         ptr
     ).into()
  }
  pub fn set_remote_endpoint(&mut self,
    val: impl ::protobuf::IntoProxied<super::grpc_gcp_handshaker_proto::Endpoint>) {

    unsafe {
      ::protobuf::__internal::runtime::message_set_sub_message(
        ::protobuf::AsMut::as_mut(self).inner,
        4,
        val
      );
    }
  }

  // rpc_versions: optional message grpc.gcp.RpcProtocolVersions
  pub fn has_rpc_versions(&self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(5)
    }
  }
  pub fn clear_rpc_versions(&mut self) {
    unsafe {
      self.inner.ptr().clear_field_at_index(
        5
      );
    }
  }
  pub fn rpc_versions_opt(&self) -> ::std::option::Option<super::grpc_gcp_transport_security_common_proto::RpcProtocolVersionsView<'_>> {
    self.has_rpc_versions().then(|| self.rpc_versions())
  }
  pub fn rpc_versions(&self) -> super::grpc_gcp_transport_security_common_proto::RpcProtocolVersionsView<'_> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(5)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(super::grpc_gcp_transport_security_common_proto::RpcProtocolVersionsView::default())
  }
  pub fn rpc_versions_mut(&mut self) -> super::grpc_gcp_transport_security_common_proto::RpcProtocolVersionsMut<'_> {
     let ptr = unsafe {
       self.inner.ptr_mut().get_or_create_mutable_message_at_index(
         5, self.inner.arena()
       ).unwrap()
     };
     ::protobuf::__internal::runtime::MessageMutInner::from_parent(
         self.as_message_mut_inner(::protobuf::__internal::Private),
         ptr
     ).into()
  }
  pub fn set_rpc_versions(&mut self,
    val: impl ::protobuf::IntoProxied<super::grpc_gcp_transport_security_common_proto::RpcProtocolVersions>) {

    unsafe {
      ::protobuf::__internal::runtime::message_set_sub_message(
        ::protobuf::AsMut::as_mut(self).inner,
        5,
        val
      );
    }
  }

  // max_frame_size: optional uint32
  pub fn max_frame_size(&self) -> u32 {
    unsafe {
      // TODO: b/361751487: This .into() and .try_into() is only
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      // perfectly (and do an unchecked conversion for
      // i32->enum types, since even for closed enums we trust
      // upb to only return one of the named values).
      self.inner.ptr().get_u32_at_index(
        6, (0u32).into()
      ).try_into().unwrap()
    }
  }
  pub fn set_max_frame_size(&mut self, val: u32) {
    unsafe {
      // TODO: b/361751487: This .into() is only here
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      //perfectly.
      self.inner.ptr_mut().set_base_field_u32_at_index(
        6, val.into()
      )
    }
  }

  // transport_protocol_preferences: optional message grpc.gcp.TransportProtocolPreferences
  pub fn has_transport_protocol_preferences(&self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(7)
    }
  }
  pub fn clear_transport_protocol_preferences(&mut self) {
    unsafe {
      self.inner.ptr().clear_field_at_index(
        7
      );
    }
  }
  pub fn transport_protocol_preferences_opt(&self) -> ::std::option::Option<super::grpc_gcp_transport_security_common_proto::TransportProtocolPreferencesView<'_>> {
    self.has_transport_protocol_preferences().then(|| self.transport_protocol_preferences())
  }
  pub fn transport_protocol_preferences(&self) -> super::grpc_gcp_transport_security_common_proto::TransportProtocolPreferencesView<'_> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(7)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(super::grpc_gcp_transport_security_common_proto::TransportProtocolPreferencesView::default())
  }
  pub fn transport_protocol_preferences_mut(&mut self) -> super::grpc_gcp_transport_security_common_proto::TransportProtocolPreferencesMut<'_> {
     let ptr = unsafe {
       self.inner.ptr_mut().get_or_create_mutable_message_at_index(
         7, self.inner.arena()
       ).unwrap()
     };
     ::protobuf::__internal::runtime::MessageMutInner::from_parent(
         self.as_message_mut_inner(::protobuf::__internal::Private),
         ptr
     ).into()
  }
  pub fn set_transport_protocol_preferences(&mut self,
    val: impl ::protobuf::IntoProxied<super::grpc_gcp_transport_security_common_proto::TransportProtocolPreferences>) {

    unsafe {
      ::protobuf::__internal::runtime::message_set_sub_message(
        ::protobuf::AsMut::as_mut(self).inner,
        7,
        val
      );
    }
  }

}  // impl StartServerHandshakeReq

impl ::std::ops::Drop for StartServerHandshakeReq {
  #[inline]
  fn drop(&mut self) {
  }
}

impl ::std::clone::Clone for StartServerHandshakeReq {
  fn clone(&self) -> Self {
    self.as_view().to_owned()
  }
}

impl ::protobuf::AsView for StartServerHandshakeReq {
  type Proxied = Self;
  fn as_view(&self) -> StartServerHandshakeReqView<'_> {
    self.as_view()
  }
}

impl ::protobuf::AsMut for StartServerHandshakeReq {
  type MutProxied = Self;
  fn as_mut(&mut self) -> StartServerHandshakeReqMut<'_> {
    self.as_mut()
  }
}

unsafe impl ::protobuf::__internal::runtime::AssociatedMiniTable for StartServerHandshakeReq {
  fn mini_table() -> ::protobuf::__internal::runtime::MiniTablePtr {
    static ONCE_LOCK: ::std::sync::OnceLock<::protobuf::__internal::runtime::MiniTableInitPtr> =
        ::std::sync::OnceLock::new();
    unsafe {
      ONCE_LOCK.get_or_init(|| {
        super::grpc_gcp_handshaker_proto::grpc__gcp__StartServerHandshakeReq_msg_init.0 =
            ::protobuf::__internal::runtime::build_mini_table("$ETG0P333)P3");
        ::protobuf::__internal::runtime::link_mini_table(
            super::grpc_gcp_handshaker_proto::grpc__gcp__StartServerHandshakeReq_msg_init.0, &[<super::grpc_gcp_handshaker_proto::start_server_handshake_req::HandshakeParametersEntry as ::protobuf::__internal::runtime::AssociatedMiniTable>::mini_table(),
            <super::grpc_gcp_handshaker_proto::Endpoint as ::protobuf::__internal::runtime::AssociatedMiniTable>::mini_table(),
            <super::grpc_gcp_handshaker_proto::Endpoint as ::protobuf::__internal::runtime::AssociatedMiniTable>::mini_table(),
            <super::grpc_gcp_transport_security_common_proto::RpcProtocolVersions as ::protobuf::__internal::runtime::AssociatedMiniTable>::mini_table(),
            <super::grpc_gcp_transport_security_common_proto::TransportProtocolPreferences as ::protobuf::__internal::runtime::AssociatedMiniTable>::mini_table(),
            ], &[]);
        ::protobuf::__internal::runtime::MiniTableInitPtr(super::grpc_gcp_handshaker_proto::grpc__gcp__StartServerHandshakeReq_msg_init.0)
      }).0
    }
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetArena for StartServerHandshakeReq {
  fn get_arena(&mut self, _private: ::protobuf::__internal::Private) -> &::protobuf::__internal::runtime::Arena {
    self.inner.arena()
  }
}

unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtrMut for StartServerHandshakeReq {
  type Msg = StartServerHandshakeReq;
  fn get_ptr_mut(&mut self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<StartServerHandshakeReq> {
    self.inner.ptr_mut()
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtr for StartServerHandshakeReq {
  type Msg = StartServerHandshakeReq;
  fn get_ptr(&self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<StartServerHandshakeReq> {
    self.inner.ptr()
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtrMut for StartServerHandshakeReqMut<'_> {
  type Msg = StartServerHandshakeReq;
  fn get_ptr_mut(&mut self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<StartServerHandshakeReq> {
    self.inner.ptr_mut()
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtr for StartServerHandshakeReqMut<'_> {
  type Msg = StartServerHandshakeReq;
  fn get_ptr(&self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<StartServerHandshakeReq> {
    self.inner.ptr()
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtr for StartServerHandshakeReqView<'_> {
  type Msg = StartServerHandshakeReq;
  fn get_ptr(&self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<StartServerHandshakeReq> {
    self.inner.ptr()
  }
}

unsafe impl ::protobuf::__internal::runtime::UpbGetArena for StartServerHandshakeReqMut<'_> {
  fn get_arena(&mut self, _private: ::protobuf::__internal::Private) -> &::protobuf::__internal::runtime::Arena {
    self.inner.arena()
  }
}

pub mod start_server_handshake_req {// This variable must not be referenced except by protobuf generated
// code.
pub(crate) static mut grpc__gcp__StartServerHandshakeReq__HandshakeParametersEntry_msg_init: ::protobuf::__internal::runtime::MiniTableInitPtr =
    ::protobuf::__internal::runtime::MiniTableInitPtr(::protobuf::__internal::runtime::MiniTablePtr::dangling());
#[allow(dead_code)]
pub(super) struct HandshakeParametersEntry;

unsafe impl ::protobuf::__internal::runtime::AssociatedMiniTable for HandshakeParametersEntry {
  fn mini_table() -> ::protobuf::__internal::runtime::MiniTablePtr {
    static ONCE_LOCK: ::std::sync::OnceLock<::protobuf::__internal::runtime::MiniTableInitPtr> =
        ::std::sync::OnceLock::new();
    unsafe {
      ONCE_LOCK.get_or_init(|| {
        super::super::grpc_gcp_handshaker_proto::start_server_handshake_req::grpc__gcp__StartServerHandshakeReq__HandshakeParametersEntry_msg_init.0 =
            ::protobuf::__internal::runtime::build_mini_table("%(P3");
        ::protobuf::__internal::runtime::link_mini_table(
            super::super::grpc_gcp_handshaker_proto::start_server_handshake_req::grpc__gcp__StartServerHandshakeReq__HandshakeParametersEntry_msg_init.0, &[<super::super::grpc_gcp_handshaker_proto::ServerHandshakeParameters as ::protobuf::__internal::runtime::AssociatedMiniTable>::mini_table(),
            ], &[]);
        ::protobuf::__internal::runtime::MiniTableInitPtr(super::super::grpc_gcp_handshaker_proto::start_server_handshake_req::grpc__gcp__StartServerHandshakeReq__HandshakeParametersEntry_msg_init.0)
      }).0
    }
  }
}

}  // pub mod start_server_handshake_req


// This variable must not be referenced except by protobuf generated
// code.
pub(crate) static mut grpc__gcp__NextHandshakeMessageReq_msg_init: ::protobuf::__internal::runtime::MiniTableInitPtr =
    ::protobuf::__internal::runtime::MiniTableInitPtr(::protobuf::__internal::runtime::MiniTablePtr::dangling());
#[allow(non_camel_case_types)]
pub struct NextHandshakeMessageReq {
  inner: ::protobuf::__internal::runtime::OwnedMessageInner<NextHandshakeMessageReq>
}

impl ::protobuf::Message for NextHandshakeMessageReq {
  type MessageView<'msg> = NextHandshakeMessageReqView<'msg>;
  type MessageMut<'msg> = NextHandshakeMessageReqMut<'msg>;
}

impl ::std::default::Default for NextHandshakeMessageReq {
  fn default() -> Self {
    Self::new()
  }
}

impl ::std::fmt::Debug for NextHandshakeMessageReq {
  fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
    write!(f, "{}", ::protobuf::__internal::runtime::debug_string(self))
  }
}

// SAFETY:
// - `NextHandshakeMessageReq` is `Sync` because it does not implement interior mutability.
//    Neither does `NextHandshakeMessageReqMut`.
unsafe impl ::std::marker::Sync for NextHandshakeMessageReq {}

// SAFETY:
// - `NextHandshakeMessageReq` is `Send` because it uniquely owns its arena and does
//   not use thread-local data.
unsafe impl ::std::marker::Send for NextHandshakeMessageReq {}

impl ::protobuf::Proxied for NextHandshakeMessageReq {
  type View<'msg> = NextHandshakeMessageReqView<'msg>;
}

impl ::protobuf::__internal::SealedInternal for NextHandshakeMessageReq {}

impl ::protobuf::MutProxied for NextHandshakeMessageReq {
  type Mut<'msg> = NextHandshakeMessageReqMut<'msg>;
}

#[derive(Copy, Clone)]
#[allow(dead_code)]
pub struct NextHandshakeMessageReqView<'msg> {
  inner: ::protobuf::__internal::runtime::MessageViewInner<'msg, NextHandshakeMessageReq>,
}

impl<'msg> ::protobuf::__internal::SealedInternal for NextHandshakeMessageReqView<'msg> {}

impl<'msg> ::protobuf::MessageView<'msg> for NextHandshakeMessageReqView<'msg> {
  type Message = NextHandshakeMessageReq;
}

impl ::std::fmt::Debug for NextHandshakeMessageReqView<'_> {
  fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
    write!(f, "{}", ::protobuf::__internal::runtime::debug_string(self))
  }
}

impl ::std::default::Default for NextHandshakeMessageReqView<'_> {
  fn default() -> NextHandshakeMessageReqView<'static> {
    ::protobuf::__internal::runtime::MessageViewInner::default().into()
  }
}

impl<'msg> From<::protobuf::__internal::runtime::MessageViewInner<'msg, NextHandshakeMessageReq>> for NextHandshakeMessageReqView<'msg> {
  fn from(inner: ::protobuf::__internal::runtime::MessageViewInner<'msg, NextHandshakeMessageReq>) -> Self {
    Self { inner }
  }
}

#[allow(dead_code)]
impl<'msg> NextHandshakeMessageReqView<'msg> {

  pub fn to_owned(&self) -> NextHandshakeMessageReq {
    ::protobuf::IntoProxied::into_proxied(*self, ::protobuf::__internal::Private)
  }

  // in_bytes: optional bytes
  pub fn in_bytes(self) -> ::protobuf::View<'msg, ::protobuf::ProtoBytes> {
    let str_view = unsafe {
      self.inner.ptr().get_string_at_index(
        0, (b"").into()
      )
    };
    unsafe { str_view.as_ref() }
  }

  // network_latency_ms: optional uint32
  pub fn network_latency_ms(self) -> u32 {
    unsafe {
      // TODO: b/361751487: This .into() and .try_into() is only
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      // perfectly (and do an unchecked conversion for
      // i32->enum types, since even for closed enums we trust
      // upb to only return one of the named values).
      self.inner.ptr().get_u32_at_index(
        1, (0u32).into()
      ).try_into().unwrap()
    }
  }

}

// SAFETY:
// - `NextHandshakeMessageReqView` is `Sync` because it does not support mutation.
unsafe impl ::std::marker::Sync for NextHandshakeMessageReqView<'_> {}

// SAFETY:
// - `NextHandshakeMessageReqView` is `Send` because while its alive a `NextHandshakeMessageReqMut` cannot.
// - `NextHandshakeMessageReqView` does not use thread-local data.
unsafe impl ::std::marker::Send for NextHandshakeMessageReqView<'_> {}

impl<'msg> ::protobuf::AsView for NextHandshakeMessageReqView<'msg> {
  type Proxied = NextHandshakeMessageReq;
  fn as_view(&self) -> ::protobuf::View<'msg, NextHandshakeMessageReq> {
    *self
  }
}

impl<'msg> ::protobuf::IntoView<'msg> for NextHandshakeMessageReqView<'msg> {
  fn into_view<'shorter>(self) -> NextHandshakeMessageReqView<'shorter>
  where
      'msg: 'shorter {
    self
  }
}

impl<'msg> ::protobuf::IntoProxied<NextHandshakeMessageReq> for NextHandshakeMessageReqView<'msg> {
  fn into_proxied(self, _private: ::protobuf::__internal::Private) -> NextHandshakeMessageReq {
    let mut dst = NextHandshakeMessageReq::new();
    assert!(unsafe {
      dst.inner.ptr_mut().deep_copy(self.inner.ptr(), dst.inner.arena())
    });
    dst
  }
}

impl<'msg> ::protobuf::IntoProxied<NextHandshakeMessageReq> for NextHandshakeMessageReqMut<'msg> {
  fn into_proxied(self, _private: ::protobuf::__internal::Private) -> NextHandshakeMessageReq {
    ::protobuf::IntoProxied::into_proxied(::protobuf::IntoView::into_view(self), _private)
  }
}

impl ::protobuf::__internal::EntityType for NextHandshakeMessageReq {
    type Tag = ::protobuf::__internal::entity_tag::MessageTag;
}

impl<'msg> ::protobuf::__internal::EntityType for NextHandshakeMessageReqView<'msg> {
    type Tag = ::protobuf::__internal::entity_tag::ViewProxyTag;
}

impl<'msg> ::protobuf::__internal::EntityType for NextHandshakeMessageReqMut<'msg> {
    type Tag = ::protobuf::__internal::entity_tag::MutProxyTag;
}

#[allow(dead_code)]
#[allow(non_camel_case_types)]
pub struct NextHandshakeMessageReqMut<'msg> {
  inner: ::protobuf::__internal::runtime::MessageMutInner<'msg, NextHandshakeMessageReq>,
}

impl<'msg> ::protobuf::__internal::SealedInternal for NextHandshakeMessageReqMut<'msg> {}

impl<'msg> ::protobuf::MessageMut<'msg> for NextHandshakeMessageReqMut<'msg> {
  type Message = NextHandshakeMessageReq;
}

impl ::std::fmt::Debug for NextHandshakeMessageReqMut<'_> {
  fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
    write!(f, "{}", ::protobuf::__internal::runtime::debug_string(self))
  }
}

impl<'msg> From<::protobuf::__internal::runtime::MessageMutInner<'msg, NextHandshakeMessageReq>> for NextHandshakeMessageReqMut<'msg> {
  fn from(inner: ::protobuf::__internal::runtime::MessageMutInner<'msg, NextHandshakeMessageReq>) -> Self {
    Self { inner }
  }
}

#[allow(dead_code)]
impl<'msg> NextHandshakeMessageReqMut<'msg> {

  #[doc(hidden)]
  pub fn as_message_mut_inner(&mut self, _private: ::protobuf::__internal::Private)
    -> ::protobuf::__internal::runtime::MessageMutInner<'msg, NextHandshakeMessageReq> {
    self.inner.reborrow()
  }

  pub fn to_owned(&self) -> NextHandshakeMessageReq {
    ::protobuf::AsView::as_view(self).to_owned()
  }

  // in_bytes: optional bytes
  pub fn in_bytes(&self) -> ::protobuf::View<'_, ::protobuf::ProtoBytes> {
    let str_view = unsafe {
      self.inner.ptr().get_string_at_index(
        0, (b"").into()
      )
    };
    unsafe { str_view.as_ref() }
  }
  pub fn set_in_bytes(&mut self, val: impl ::protobuf::IntoProxied<::protobuf::ProtoBytes>) {
    unsafe {
      ::protobuf::__internal::runtime::message_set_bytes_field(
        ::protobuf::AsMut::as_mut(self).inner,
        0,
        val);
    }
  }

  // network_latency_ms: optional uint32
  pub fn network_latency_ms(&self) -> u32 {
    unsafe {
      // TODO: b/361751487: This .into() and .try_into() is only
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      // perfectly (and do an unchecked conversion for
      // i32->enum types, since even for closed enums we trust
      // upb to only return one of the named values).
      self.inner.ptr().get_u32_at_index(
        1, (0u32).into()
      ).try_into().unwrap()
    }
  }
  pub fn set_network_latency_ms(&mut self, val: u32) {
    unsafe {
      // TODO: b/361751487: This .into() is only here
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      //perfectly.
      self.inner.ptr_mut().set_base_field_u32_at_index(
        1, val.into()
      )
    }
  }

}

// SAFETY:
// - `NextHandshakeMessageReqMut` does not perform any shared mutation.
unsafe impl ::std::marker::Send for NextHandshakeMessageReqMut<'_> {}

// SAFETY:
// - `NextHandshakeMessageReqMut` does not perform any shared mutation.
unsafe impl ::std::marker::Sync for NextHandshakeMessageReqMut<'_> {}

impl<'msg> ::protobuf::AsView for NextHandshakeMessageReqMut<'msg> {
  type Proxied = NextHandshakeMessageReq;
  fn as_view(&self) -> ::protobuf::View<'_, NextHandshakeMessageReq> {
    self.inner.as_view().into()
  }
}

impl<'msg> ::protobuf::IntoView<'msg> for NextHandshakeMessageReqMut<'msg> {
  fn into_view<'shorter>(self) -> ::protobuf::View<'shorter, NextHandshakeMessageReq>
  where
      'msg: 'shorter {
    self.inner.as_view().into()
  }
}

impl<'msg> ::protobuf::AsMut for NextHandshakeMessageReqMut<'msg> {
  type MutProxied = NextHandshakeMessageReq;
  fn as_mut(&mut self) -> NextHandshakeMessageReqMut<'msg> {
    self.inner.reborrow().into()
  }
}

impl<'msg> ::protobuf::IntoMut<'msg> for NextHandshakeMessageReqMut<'msg> {
  fn into_mut<'shorter>(self) -> NextHandshakeMessageReqMut<'shorter>
  where
      'msg: 'shorter {
    self
  }
}

#[allow(dead_code)]
impl NextHandshakeMessageReq {
  pub fn new() -> Self {
    Self { inner: ::protobuf::__internal::runtime::OwnedMessageInner::<Self>::new() }
  }


  #[doc(hidden)]
  pub fn as_message_mut_inner(&mut self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessageMutInner<'_, NextHandshakeMessageReq> {
    ::protobuf::__internal::runtime::MessageMutInner::mut_of_owned(&mut self.inner)
  }

  pub fn as_view(&self) -> NextHandshakeMessageReqView<'_> {
    ::protobuf::__internal::runtime::MessageViewInner::view_of_owned(&self.inner).into()
  }

  pub fn as_mut(&mut self) -> NextHandshakeMessageReqMut<'_> {
    ::protobuf::__internal::runtime::MessageMutInner::mut_of_owned(&mut self.inner).into()
  }

  // in_bytes: optional bytes
  pub fn in_bytes(&self) -> ::protobuf::View<'_, ::protobuf::ProtoBytes> {
    let str_view = unsafe {
      self.inner.ptr().get_string_at_index(
        0, (b"").into()
      )
    };
    unsafe { str_view.as_ref() }
  }
  pub fn set_in_bytes(&mut self, val: impl ::protobuf::IntoProxied<::protobuf::ProtoBytes>) {
    unsafe {
      ::protobuf::__internal::runtime::message_set_bytes_field(
        ::protobuf::AsMut::as_mut(self).inner,
        0,
        val);
    }
  }

  // network_latency_ms: optional uint32
  pub fn network_latency_ms(&self) -> u32 {
    unsafe {
      // TODO: b/361751487: This .into() and .try_into() is only
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      // perfectly (and do an unchecked conversion for
      // i32->enum types, since even for closed enums we trust
      // upb to only return one of the named values).
      self.inner.ptr().get_u32_at_index(
        1, (0u32).into()
      ).try_into().unwrap()
    }
  }
  pub fn set_network_latency_ms(&mut self, val: u32) {
    unsafe {
      // TODO: b/361751487: This .into() is only here
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      //perfectly.
      self.inner.ptr_mut().set_base_field_u32_at_index(
        1, val.into()
      )
    }
  }

}  // impl NextHandshakeMessageReq

impl ::std::ops::Drop for NextHandshakeMessageReq {
  #[inline]
  fn drop(&mut self) {
  }
}

impl ::std::clone::Clone for NextHandshakeMessageReq {
  fn clone(&self) -> Self {
    self.as_view().to_owned()
  }
}

impl ::protobuf::AsView for NextHandshakeMessageReq {
  type Proxied = Self;
  fn as_view(&self) -> NextHandshakeMessageReqView<'_> {
    self.as_view()
  }
}

impl ::protobuf::AsMut for NextHandshakeMessageReq {
  type MutProxied = Self;
  fn as_mut(&mut self) -> NextHandshakeMessageReqMut<'_> {
    self.as_mut()
  }
}

unsafe impl ::protobuf::__internal::runtime::AssociatedMiniTable for NextHandshakeMessageReq {
  fn mini_table() -> ::protobuf::__internal::runtime::MiniTablePtr {
    static ONCE_LOCK: ::std::sync::OnceLock<::protobuf::__internal::runtime::MiniTableInitPtr> =
        ::std::sync::OnceLock::new();
    unsafe {
      ONCE_LOCK.get_or_init(|| {
        super::grpc_gcp_handshaker_proto::grpc__gcp__NextHandshakeMessageReq_msg_init.0 =
            ::protobuf::__internal::runtime::build_mini_table("$0P)P");
        ::protobuf::__internal::runtime::link_mini_table(
            super::grpc_gcp_handshaker_proto::grpc__gcp__NextHandshakeMessageReq_msg_init.0, &[], &[]);
        ::protobuf::__internal::runtime::MiniTableInitPtr(super::grpc_gcp_handshaker_proto::grpc__gcp__NextHandshakeMessageReq_msg_init.0)
      }).0
    }
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetArena for NextHandshakeMessageReq {
  fn get_arena(&mut self, _private: ::protobuf::__internal::Private) -> &::protobuf::__internal::runtime::Arena {
    self.inner.arena()
  }
}

unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtrMut for NextHandshakeMessageReq {
  type Msg = NextHandshakeMessageReq;
  fn get_ptr_mut(&mut self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<NextHandshakeMessageReq> {
    self.inner.ptr_mut()
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtr for NextHandshakeMessageReq {
  type Msg = NextHandshakeMessageReq;
  fn get_ptr(&self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<NextHandshakeMessageReq> {
    self.inner.ptr()
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtrMut for NextHandshakeMessageReqMut<'_> {
  type Msg = NextHandshakeMessageReq;
  fn get_ptr_mut(&mut self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<NextHandshakeMessageReq> {
    self.inner.ptr_mut()
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtr for NextHandshakeMessageReqMut<'_> {
  type Msg = NextHandshakeMessageReq;
  fn get_ptr(&self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<NextHandshakeMessageReq> {
    self.inner.ptr()
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtr for NextHandshakeMessageReqView<'_> {
  type Msg = NextHandshakeMessageReq;
  fn get_ptr(&self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<NextHandshakeMessageReq> {
    self.inner.ptr()
  }
}

unsafe impl ::protobuf::__internal::runtime::UpbGetArena for NextHandshakeMessageReqMut<'_> {
  fn get_arena(&mut self, _private: ::protobuf::__internal::Private) -> &::protobuf::__internal::runtime::Arena {
    self.inner.arena()
  }
}



// This variable must not be referenced except by protobuf generated
// code.
pub(crate) static mut grpc__gcp__HandshakerReq_msg_init: ::protobuf::__internal::runtime::MiniTableInitPtr =
    ::protobuf::__internal::runtime::MiniTableInitPtr(::protobuf::__internal::runtime::MiniTablePtr::dangling());
#[allow(non_camel_case_types)]
pub struct HandshakerReq {
  inner: ::protobuf::__internal::runtime::OwnedMessageInner<HandshakerReq>
}

impl ::protobuf::Message for HandshakerReq {
  type MessageView<'msg> = HandshakerReqView<'msg>;
  type MessageMut<'msg> = HandshakerReqMut<'msg>;
}

impl ::std::default::Default for HandshakerReq {
  fn default() -> Self {
    Self::new()
  }
}

impl ::std::fmt::Debug for HandshakerReq {
  fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
    write!(f, "{}", ::protobuf::__internal::runtime::debug_string(self))
  }
}

// SAFETY:
// - `HandshakerReq` is `Sync` because it does not implement interior mutability.
//    Neither does `HandshakerReqMut`.
unsafe impl ::std::marker::Sync for HandshakerReq {}

// SAFETY:
// - `HandshakerReq` is `Send` because it uniquely owns its arena and does
//   not use thread-local data.
unsafe impl ::std::marker::Send for HandshakerReq {}

impl ::protobuf::Proxied for HandshakerReq {
  type View<'msg> = HandshakerReqView<'msg>;
}

impl ::protobuf::__internal::SealedInternal for HandshakerReq {}

impl ::protobuf::MutProxied for HandshakerReq {
  type Mut<'msg> = HandshakerReqMut<'msg>;
}

#[derive(Copy, Clone)]
#[allow(dead_code)]
pub struct HandshakerReqView<'msg> {
  inner: ::protobuf::__internal::runtime::MessageViewInner<'msg, HandshakerReq>,
}

impl<'msg> ::protobuf::__internal::SealedInternal for HandshakerReqView<'msg> {}

impl<'msg> ::protobuf::MessageView<'msg> for HandshakerReqView<'msg> {
  type Message = HandshakerReq;
}

impl ::std::fmt::Debug for HandshakerReqView<'_> {
  fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
    write!(f, "{}", ::protobuf::__internal::runtime::debug_string(self))
  }
}

impl ::std::default::Default for HandshakerReqView<'_> {
  fn default() -> HandshakerReqView<'static> {
    ::protobuf::__internal::runtime::MessageViewInner::default().into()
  }
}

impl<'msg> From<::protobuf::__internal::runtime::MessageViewInner<'msg, HandshakerReq>> for HandshakerReqView<'msg> {
  fn from(inner: ::protobuf::__internal::runtime::MessageViewInner<'msg, HandshakerReq>) -> Self {
    Self { inner }
  }
}

#[allow(dead_code)]
impl<'msg> HandshakerReqView<'msg> {

  pub fn to_owned(&self) -> HandshakerReq {
    ::protobuf::IntoProxied::into_proxied(*self, ::protobuf::__internal::Private)
  }

  // client_start: optional message grpc.gcp.StartClientHandshakeReq
  pub fn has_client_start(self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(0)
    }
  }
  pub fn client_start_opt(self) -> ::std::option::Option<super::grpc_gcp_handshaker_proto::StartClientHandshakeReqView<'msg>> {
    self.has_client_start().then(|| self.client_start())
  }
  pub fn client_start(self) -> super::grpc_gcp_handshaker_proto::StartClientHandshakeReqView<'msg> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(0)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(super::grpc_gcp_handshaker_proto::StartClientHandshakeReqView::default())
  }

  // server_start: optional message grpc.gcp.StartServerHandshakeReq
  pub fn has_server_start(self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(1)
    }
  }
  pub fn server_start_opt(self) -> ::std::option::Option<super::grpc_gcp_handshaker_proto::StartServerHandshakeReqView<'msg>> {
    self.has_server_start().then(|| self.server_start())
  }
  pub fn server_start(self) -> super::grpc_gcp_handshaker_proto::StartServerHandshakeReqView<'msg> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(1)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(super::grpc_gcp_handshaker_proto::StartServerHandshakeReqView::default())
  }

  // next: optional message grpc.gcp.NextHandshakeMessageReq
  pub fn has_next(self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(2)
    }
  }
  pub fn next_opt(self) -> ::std::option::Option<super::grpc_gcp_handshaker_proto::NextHandshakeMessageReqView<'msg>> {
    self.has_next().then(|| self.next())
  }
  pub fn next(self) -> super::grpc_gcp_handshaker_proto::NextHandshakeMessageReqView<'msg> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(2)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(super::grpc_gcp_handshaker_proto::NextHandshakeMessageReqView::default())
  }

  pub fn req_oneof(self) -> super::grpc_gcp_handshaker_proto::handshaker_req::ReqOneofOneof<'msg> {
    match self.req_oneof_case() {
      super::grpc_gcp_handshaker_proto::handshaker_req::ReqOneofCase::ClientStart =>
          super::grpc_gcp_handshaker_proto::handshaker_req::ReqOneofOneof::ClientStart(self.client_start()),
      super::grpc_gcp_handshaker_proto::handshaker_req::ReqOneofCase::ServerStart =>
          super::grpc_gcp_handshaker_proto::handshaker_req::ReqOneofOneof::ServerStart(self.server_start()),
      super::grpc_gcp_handshaker_proto::handshaker_req::ReqOneofCase::Next =>
          super::grpc_gcp_handshaker_proto::handshaker_req::ReqOneofOneof::Next(self.next()),
      _ => super::grpc_gcp_handshaker_proto::handshaker_req::ReqOneofOneof::not_set(std::marker::PhantomData)
    }
  }

  pub fn req_oneof_case(self) -> super::grpc_gcp_handshaker_proto::handshaker_req::ReqOneofCase {
    unsafe {
      let field_num = <Self as ::protobuf::__internal::runtime::UpbGetMessagePtr>::get_ptr(
          &self, ::protobuf::__internal::Private)
          .which_oneof_field_number_by_index(0);
      super::grpc_gcp_handshaker_proto::handshaker_req::ReqOneofCase::try_from(field_num).unwrap_unchecked()
    }
  }
}

// SAFETY:
// - `HandshakerReqView` is `Sync` because it does not support mutation.
unsafe impl ::std::marker::Sync for HandshakerReqView<'_> {}

// SAFETY:
// - `HandshakerReqView` is `Send` because while its alive a `HandshakerReqMut` cannot.
// - `HandshakerReqView` does not use thread-local data.
unsafe impl ::std::marker::Send for HandshakerReqView<'_> {}

impl<'msg> ::protobuf::AsView for HandshakerReqView<'msg> {
  type Proxied = HandshakerReq;
  fn as_view(&self) -> ::protobuf::View<'msg, HandshakerReq> {
    *self
  }
}

impl<'msg> ::protobuf::IntoView<'msg> for HandshakerReqView<'msg> {
  fn into_view<'shorter>(self) -> HandshakerReqView<'shorter>
  where
      'msg: 'shorter {
    self
  }
}

impl<'msg> ::protobuf::IntoProxied<HandshakerReq> for HandshakerReqView<'msg> {
  fn into_proxied(self, _private: ::protobuf::__internal::Private) -> HandshakerReq {
    let mut dst = HandshakerReq::new();
    assert!(unsafe {
      dst.inner.ptr_mut().deep_copy(self.inner.ptr(), dst.inner.arena())
    });
    dst
  }
}

impl<'msg> ::protobuf::IntoProxied<HandshakerReq> for HandshakerReqMut<'msg> {
  fn into_proxied(self, _private: ::protobuf::__internal::Private) -> HandshakerReq {
    ::protobuf::IntoProxied::into_proxied(::protobuf::IntoView::into_view(self), _private)
  }
}

impl ::protobuf::__internal::EntityType for HandshakerReq {
    type Tag = ::protobuf::__internal::entity_tag::MessageTag;
}

impl<'msg> ::protobuf::__internal::EntityType for HandshakerReqView<'msg> {
    type Tag = ::protobuf::__internal::entity_tag::ViewProxyTag;
}

impl<'msg> ::protobuf::__internal::EntityType for HandshakerReqMut<'msg> {
    type Tag = ::protobuf::__internal::entity_tag::MutProxyTag;
}

#[allow(dead_code)]
#[allow(non_camel_case_types)]
pub struct HandshakerReqMut<'msg> {
  inner: ::protobuf::__internal::runtime::MessageMutInner<'msg, HandshakerReq>,
}

impl<'msg> ::protobuf::__internal::SealedInternal for HandshakerReqMut<'msg> {}

impl<'msg> ::protobuf::MessageMut<'msg> for HandshakerReqMut<'msg> {
  type Message = HandshakerReq;
}

impl ::std::fmt::Debug for HandshakerReqMut<'_> {
  fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
    write!(f, "{}", ::protobuf::__internal::runtime::debug_string(self))
  }
}

impl<'msg> From<::protobuf::__internal::runtime::MessageMutInner<'msg, HandshakerReq>> for HandshakerReqMut<'msg> {
  fn from(inner: ::protobuf::__internal::runtime::MessageMutInner<'msg, HandshakerReq>) -> Self {
    Self { inner }
  }
}

#[allow(dead_code)]
impl<'msg> HandshakerReqMut<'msg> {

  #[doc(hidden)]
  pub fn as_message_mut_inner(&mut self, _private: ::protobuf::__internal::Private)
    -> ::protobuf::__internal::runtime::MessageMutInner<'msg, HandshakerReq> {
    self.inner.reborrow()
  }

  pub fn to_owned(&self) -> HandshakerReq {
    ::protobuf::AsView::as_view(self).to_owned()
  }

  // client_start: optional message grpc.gcp.StartClientHandshakeReq
  pub fn has_client_start(&self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(0)
    }
  }
  pub fn clear_client_start(&mut self) {
    unsafe {
      self.inner.ptr().clear_field_at_index(
        0
      );
    }
  }
  pub fn client_start_opt(&self) -> ::std::option::Option<super::grpc_gcp_handshaker_proto::StartClientHandshakeReqView<'_>> {
    self.has_client_start().then(|| self.client_start())
  }
  pub fn client_start(&self) -> super::grpc_gcp_handshaker_proto::StartClientHandshakeReqView<'_> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(0)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(super::grpc_gcp_handshaker_proto::StartClientHandshakeReqView::default())
  }
  pub fn client_start_mut(&mut self) -> super::grpc_gcp_handshaker_proto::StartClientHandshakeReqMut<'_> {
     let ptr = unsafe {
       self.inner.ptr_mut().get_or_create_mutable_message_at_index(
         0, self.inner.arena()
       ).unwrap()
     };
     ::protobuf::__internal::runtime::MessageMutInner::from_parent(
         self.as_message_mut_inner(::protobuf::__internal::Private),
         ptr
     ).into()
  }
  pub fn set_client_start(&mut self,
    val: impl ::protobuf::IntoProxied<super::grpc_gcp_handshaker_proto::StartClientHandshakeReq>) {

    unsafe {
      ::protobuf::__internal::runtime::message_set_sub_message(
        ::protobuf::AsMut::as_mut(self).inner,
        0,
        val
      );
    }
  }

  // server_start: optional message grpc.gcp.StartServerHandshakeReq
  pub fn has_server_start(&self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(1)
    }
  }
  pub fn clear_server_start(&mut self) {
    unsafe {
      self.inner.ptr().clear_field_at_index(
        1
      );
    }
  }
  pub fn server_start_opt(&self) -> ::std::option::Option<super::grpc_gcp_handshaker_proto::StartServerHandshakeReqView<'_>> {
    self.has_server_start().then(|| self.server_start())
  }
  pub fn server_start(&self) -> super::grpc_gcp_handshaker_proto::StartServerHandshakeReqView<'_> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(1)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(super::grpc_gcp_handshaker_proto::StartServerHandshakeReqView::default())
  }
  pub fn server_start_mut(&mut self) -> super::grpc_gcp_handshaker_proto::StartServerHandshakeReqMut<'_> {
     let ptr = unsafe {
       self.inner.ptr_mut().get_or_create_mutable_message_at_index(
         1, self.inner.arena()
       ).unwrap()
     };
     ::protobuf::__internal::runtime::MessageMutInner::from_parent(
         self.as_message_mut_inner(::protobuf::__internal::Private),
         ptr
     ).into()
  }
  pub fn set_server_start(&mut self,
    val: impl ::protobuf::IntoProxied<super::grpc_gcp_handshaker_proto::StartServerHandshakeReq>) {

    unsafe {
      ::protobuf::__internal::runtime::message_set_sub_message(
        ::protobuf::AsMut::as_mut(self).inner,
        1,
        val
      );
    }
  }

  // next: optional message grpc.gcp.NextHandshakeMessageReq
  pub fn has_next(&self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(2)
    }
  }
  pub fn clear_next(&mut self) {
    unsafe {
      self.inner.ptr().clear_field_at_index(
        2
      );
    }
  }
  pub fn next_opt(&self) -> ::std::option::Option<super::grpc_gcp_handshaker_proto::NextHandshakeMessageReqView<'_>> {
    self.has_next().then(|| self.next())
  }
  pub fn next(&self) -> super::grpc_gcp_handshaker_proto::NextHandshakeMessageReqView<'_> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(2)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(super::grpc_gcp_handshaker_proto::NextHandshakeMessageReqView::default())
  }
  pub fn next_mut(&mut self) -> super::grpc_gcp_handshaker_proto::NextHandshakeMessageReqMut<'_> {
     let ptr = unsafe {
       self.inner.ptr_mut().get_or_create_mutable_message_at_index(
         2, self.inner.arena()
       ).unwrap()
     };
     ::protobuf::__internal::runtime::MessageMutInner::from_parent(
         self.as_message_mut_inner(::protobuf::__internal::Private),
         ptr
     ).into()
  }
  pub fn set_next(&mut self,
    val: impl ::protobuf::IntoProxied<super::grpc_gcp_handshaker_proto::NextHandshakeMessageReq>) {

    unsafe {
      ::protobuf::__internal::runtime::message_set_sub_message(
        ::protobuf::AsMut::as_mut(self).inner,
        2,
        val
      );
    }
  }

  pub fn req_oneof(&self) -> super::grpc_gcp_handshaker_proto::handshaker_req::ReqOneofOneof<'_> {
    match &self.req_oneof_case() {
      super::grpc_gcp_handshaker_proto::handshaker_req::ReqOneofCase::ClientStart =>
          super::grpc_gcp_handshaker_proto::handshaker_req::ReqOneofOneof::ClientStart(self.client_start()),
      super::grpc_gcp_handshaker_proto::handshaker_req::ReqOneofCase::ServerStart =>
          super::grpc_gcp_handshaker_proto::handshaker_req::ReqOneofOneof::ServerStart(self.server_start()),
      super::grpc_gcp_handshaker_proto::handshaker_req::ReqOneofCase::Next =>
          super::grpc_gcp_handshaker_proto::handshaker_req::ReqOneofOneof::Next(self.next()),
      _ => super::grpc_gcp_handshaker_proto::handshaker_req::ReqOneofOneof::not_set(std::marker::PhantomData)
    }
  }

  pub fn req_oneof_case(&self) -> super::grpc_gcp_handshaker_proto::handshaker_req::ReqOneofCase {
    unsafe {
      let field_num = <Self as ::protobuf::__internal::runtime::UpbGetMessagePtr>::get_ptr(
          &self, ::protobuf::__internal::Private)
          .which_oneof_field_number_by_index(0);
      super::grpc_gcp_handshaker_proto::handshaker_req::ReqOneofCase::try_from(field_num).unwrap_unchecked()
    }
  }
}

// SAFETY:
// - `HandshakerReqMut` does not perform any shared mutation.
unsafe impl ::std::marker::Send for HandshakerReqMut<'_> {}

// SAFETY:
// - `HandshakerReqMut` does not perform any shared mutation.
unsafe impl ::std::marker::Sync for HandshakerReqMut<'_> {}

impl<'msg> ::protobuf::AsView for HandshakerReqMut<'msg> {
  type Proxied = HandshakerReq;
  fn as_view(&self) -> ::protobuf::View<'_, HandshakerReq> {
    self.inner.as_view().into()
  }
}

impl<'msg> ::protobuf::IntoView<'msg> for HandshakerReqMut<'msg> {
  fn into_view<'shorter>(self) -> ::protobuf::View<'shorter, HandshakerReq>
  where
      'msg: 'shorter {
    self.inner.as_view().into()
  }
}

impl<'msg> ::protobuf::AsMut for HandshakerReqMut<'msg> {
  type MutProxied = HandshakerReq;
  fn as_mut(&mut self) -> HandshakerReqMut<'msg> {
    self.inner.reborrow().into()
  }
}

impl<'msg> ::protobuf::IntoMut<'msg> for HandshakerReqMut<'msg> {
  fn into_mut<'shorter>(self) -> HandshakerReqMut<'shorter>
  where
      'msg: 'shorter {
    self
  }
}

#[allow(dead_code)]
impl HandshakerReq {
  pub fn new() -> Self {
    Self { inner: ::protobuf::__internal::runtime::OwnedMessageInner::<Self>::new() }
  }


  #[doc(hidden)]
  pub fn as_message_mut_inner(&mut self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessageMutInner<'_, HandshakerReq> {
    ::protobuf::__internal::runtime::MessageMutInner::mut_of_owned(&mut self.inner)
  }

  pub fn as_view(&self) -> HandshakerReqView<'_> {
    ::protobuf::__internal::runtime::MessageViewInner::view_of_owned(&self.inner).into()
  }

  pub fn as_mut(&mut self) -> HandshakerReqMut<'_> {
    ::protobuf::__internal::runtime::MessageMutInner::mut_of_owned(&mut self.inner).into()
  }

  // client_start: optional message grpc.gcp.StartClientHandshakeReq
  pub fn has_client_start(&self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(0)
    }
  }
  pub fn clear_client_start(&mut self) {
    unsafe {
      self.inner.ptr().clear_field_at_index(
        0
      );
    }
  }
  pub fn client_start_opt(&self) -> ::std::option::Option<super::grpc_gcp_handshaker_proto::StartClientHandshakeReqView<'_>> {
    self.has_client_start().then(|| self.client_start())
  }
  pub fn client_start(&self) -> super::grpc_gcp_handshaker_proto::StartClientHandshakeReqView<'_> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(0)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(super::grpc_gcp_handshaker_proto::StartClientHandshakeReqView::default())
  }
  pub fn client_start_mut(&mut self) -> super::grpc_gcp_handshaker_proto::StartClientHandshakeReqMut<'_> {
     let ptr = unsafe {
       self.inner.ptr_mut().get_or_create_mutable_message_at_index(
         0, self.inner.arena()
       ).unwrap()
     };
     ::protobuf::__internal::runtime::MessageMutInner::from_parent(
         self.as_message_mut_inner(::protobuf::__internal::Private),
         ptr
     ).into()
  }
  pub fn set_client_start(&mut self,
    val: impl ::protobuf::IntoProxied<super::grpc_gcp_handshaker_proto::StartClientHandshakeReq>) {

    unsafe {
      ::protobuf::__internal::runtime::message_set_sub_message(
        ::protobuf::AsMut::as_mut(self).inner,
        0,
        val
      );
    }
  }

  // server_start: optional message grpc.gcp.StartServerHandshakeReq
  pub fn has_server_start(&self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(1)
    }
  }
  pub fn clear_server_start(&mut self) {
    unsafe {
      self.inner.ptr().clear_field_at_index(
        1
      );
    }
  }
  pub fn server_start_opt(&self) -> ::std::option::Option<super::grpc_gcp_handshaker_proto::StartServerHandshakeReqView<'_>> {
    self.has_server_start().then(|| self.server_start())
  }
  pub fn server_start(&self) -> super::grpc_gcp_handshaker_proto::StartServerHandshakeReqView<'_> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(1)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(super::grpc_gcp_handshaker_proto::StartServerHandshakeReqView::default())
  }
  pub fn server_start_mut(&mut self) -> super::grpc_gcp_handshaker_proto::StartServerHandshakeReqMut<'_> {
     let ptr = unsafe {
       self.inner.ptr_mut().get_or_create_mutable_message_at_index(
         1, self.inner.arena()
       ).unwrap()
     };
     ::protobuf::__internal::runtime::MessageMutInner::from_parent(
         self.as_message_mut_inner(::protobuf::__internal::Private),
         ptr
     ).into()
  }
  pub fn set_server_start(&mut self,
    val: impl ::protobuf::IntoProxied<super::grpc_gcp_handshaker_proto::StartServerHandshakeReq>) {

    unsafe {
      ::protobuf::__internal::runtime::message_set_sub_message(
        ::protobuf::AsMut::as_mut(self).inner,
        1,
        val
      );
    }
  }

  // next: optional message grpc.gcp.NextHandshakeMessageReq
  pub fn has_next(&self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(2)
    }
  }
  pub fn clear_next(&mut self) {
    unsafe {
      self.inner.ptr().clear_field_at_index(
        2
      );
    }
  }
  pub fn next_opt(&self) -> ::std::option::Option<super::grpc_gcp_handshaker_proto::NextHandshakeMessageReqView<'_>> {
    self.has_next().then(|| self.next())
  }
  pub fn next(&self) -> super::grpc_gcp_handshaker_proto::NextHandshakeMessageReqView<'_> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(2)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(super::grpc_gcp_handshaker_proto::NextHandshakeMessageReqView::default())
  }
  pub fn next_mut(&mut self) -> super::grpc_gcp_handshaker_proto::NextHandshakeMessageReqMut<'_> {
     let ptr = unsafe {
       self.inner.ptr_mut().get_or_create_mutable_message_at_index(
         2, self.inner.arena()
       ).unwrap()
     };
     ::protobuf::__internal::runtime::MessageMutInner::from_parent(
         self.as_message_mut_inner(::protobuf::__internal::Private),
         ptr
     ).into()
  }
  pub fn set_next(&mut self,
    val: impl ::protobuf::IntoProxied<super::grpc_gcp_handshaker_proto::NextHandshakeMessageReq>) {

    unsafe {
      ::protobuf::__internal::runtime::message_set_sub_message(
        ::protobuf::AsMut::as_mut(self).inner,
        2,
        val
      );
    }
  }

  pub fn req_oneof(&self) -> super::grpc_gcp_handshaker_proto::handshaker_req::ReqOneofOneof<'_> {
    match &self.req_oneof_case() {
      super::grpc_gcp_handshaker_proto::handshaker_req::ReqOneofCase::ClientStart =>
          super::grpc_gcp_handshaker_proto::handshaker_req::ReqOneofOneof::ClientStart(self.client_start()),
      super::grpc_gcp_handshaker_proto::handshaker_req::ReqOneofCase::ServerStart =>
          super::grpc_gcp_handshaker_proto::handshaker_req::ReqOneofOneof::ServerStart(self.server_start()),
      super::grpc_gcp_handshaker_proto::handshaker_req::ReqOneofCase::Next =>
          super::grpc_gcp_handshaker_proto::handshaker_req::ReqOneofOneof::Next(self.next()),
      _ => super::grpc_gcp_handshaker_proto::handshaker_req::ReqOneofOneof::not_set(std::marker::PhantomData)
    }
  }

  pub fn req_oneof_case(&self) -> super::grpc_gcp_handshaker_proto::handshaker_req::ReqOneofCase {
    unsafe {
      let field_num = <Self as ::protobuf::__internal::runtime::UpbGetMessagePtr>::get_ptr(
          &self, ::protobuf::__internal::Private)
          .which_oneof_field_number_by_index(0);
      super::grpc_gcp_handshaker_proto::handshaker_req::ReqOneofCase::try_from(field_num).unwrap_unchecked()
    }
  }
}  // impl HandshakerReq

impl ::std::ops::Drop for HandshakerReq {
  #[inline]
  fn drop(&mut self) {
  }
}

impl ::std::clone::Clone for HandshakerReq {
  fn clone(&self) -> Self {
    self.as_view().to_owned()
  }
}

impl ::protobuf::AsView for HandshakerReq {
  type Proxied = Self;
  fn as_view(&self) -> HandshakerReqView<'_> {
    self.as_view()
  }
}

impl ::protobuf::AsMut for HandshakerReq {
  type MutProxied = Self;
  fn as_mut(&mut self) -> HandshakerReqMut<'_> {
    self.as_mut()
  }
}

unsafe impl ::protobuf::__internal::runtime::AssociatedMiniTable for HandshakerReq {
  fn mini_table() -> ::protobuf::__internal::runtime::MiniTablePtr {
    static ONCE_LOCK: ::std::sync::OnceLock<::protobuf::__internal::runtime::MiniTableInitPtr> =
        ::std::sync::OnceLock::new();
    unsafe {
      ONCE_LOCK.get_or_init(|| {
        super::grpc_gcp_handshaker_proto::grpc__gcp__HandshakerReq_msg_init.0 =
            ::protobuf::__internal::runtime::build_mini_table("$333^!|#|$");
        ::protobuf::__internal::runtime::link_mini_table(
            super::grpc_gcp_handshaker_proto::grpc__gcp__HandshakerReq_msg_init.0, &[<super::grpc_gcp_handshaker_proto::StartClientHandshakeReq as ::protobuf::__internal::runtime::AssociatedMiniTable>::mini_table(),
            <super::grpc_gcp_handshaker_proto::StartServerHandshakeReq as ::protobuf::__internal::runtime::AssociatedMiniTable>::mini_table(),
            <super::grpc_gcp_handshaker_proto::NextHandshakeMessageReq as ::protobuf::__internal::runtime::AssociatedMiniTable>::mini_table(),
            ], &[]);
        ::protobuf::__internal::runtime::MiniTableInitPtr(super::grpc_gcp_handshaker_proto::grpc__gcp__HandshakerReq_msg_init.0)
      }).0
    }
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetArena for HandshakerReq {
  fn get_arena(&mut self, _private: ::protobuf::__internal::Private) -> &::protobuf::__internal::runtime::Arena {
    self.inner.arena()
  }
}

unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtrMut for HandshakerReq {
  type Msg = HandshakerReq;
  fn get_ptr_mut(&mut self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<HandshakerReq> {
    self.inner.ptr_mut()
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtr for HandshakerReq {
  type Msg = HandshakerReq;
  fn get_ptr(&self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<HandshakerReq> {
    self.inner.ptr()
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtrMut for HandshakerReqMut<'_> {
  type Msg = HandshakerReq;
  fn get_ptr_mut(&mut self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<HandshakerReq> {
    self.inner.ptr_mut()
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtr for HandshakerReqMut<'_> {
  type Msg = HandshakerReq;
  fn get_ptr(&self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<HandshakerReq> {
    self.inner.ptr()
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtr for HandshakerReqView<'_> {
  type Msg = HandshakerReq;
  fn get_ptr(&self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<HandshakerReq> {
    self.inner.ptr()
  }
}

unsafe impl ::protobuf::__internal::runtime::UpbGetArena for HandshakerReqMut<'_> {
  fn get_arena(&mut self, _private: ::protobuf::__internal::Private) -> &::protobuf::__internal::runtime::Arena {
    self.inner.arena()
  }
}

pub mod handshaker_req {

#[non_exhaustive]
#[derive(Debug, Clone, Copy)]
#[allow(dead_code)]
#[repr(u32)]
pub enum ReqOneofOneof<'msg> {
  ClientStart(::protobuf::View<'msg, super::super::grpc_gcp_handshaker_proto::StartClientHandshakeReq>) = 1,
  ServerStart(::protobuf::View<'msg, super::super::grpc_gcp_handshaker_proto::StartServerHandshakeReq>) = 2,
  Next(::protobuf::View<'msg, super::super::grpc_gcp_handshaker_proto::NextHandshakeMessageReq>) = 3,

  not_set(std::marker::PhantomData<&'msg ()>) = 0
}
#[repr(C)]
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
#[non_exhaustive]
#[allow(dead_code)]
pub enum ReqOneofCase {
  ClientStart = 1,
  ServerStart = 2,
  Next = 3,

  not_set = 0
}

impl ReqOneofCase {
  #[allow(dead_code)]
  pub(crate) fn try_from(v: u32) -> ::std::option::Option<ReqOneofCase> {
    match v {
      0 => Some(ReqOneofCase::not_set),
      1 => Some(ReqOneofCase::ClientStart),
      2 => Some(ReqOneofCase::ServerStart),
      3 => Some(ReqOneofCase::Next),
      _ => None
    }
  }
}
}  // pub mod handshaker_req


// This variable must not be referenced except by protobuf generated
// code.
pub(crate) static mut grpc__gcp__HandshakerResult_msg_init: ::protobuf::__internal::runtime::MiniTableInitPtr =
    ::protobuf::__internal::runtime::MiniTableInitPtr(::protobuf::__internal::runtime::MiniTablePtr::dangling());
#[allow(non_camel_case_types)]
pub struct HandshakerResult {
  inner: ::protobuf::__internal::runtime::OwnedMessageInner<HandshakerResult>
}

impl ::protobuf::Message for HandshakerResult {
  type MessageView<'msg> = HandshakerResultView<'msg>;
  type MessageMut<'msg> = HandshakerResultMut<'msg>;
}

impl ::std::default::Default for HandshakerResult {
  fn default() -> Self {
    Self::new()
  }
}

impl ::std::fmt::Debug for HandshakerResult {
  fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
    write!(f, "{}", ::protobuf::__internal::runtime::debug_string(self))
  }
}

// SAFETY:
// - `HandshakerResult` is `Sync` because it does not implement interior mutability.
//    Neither does `HandshakerResultMut`.
unsafe impl ::std::marker::Sync for HandshakerResult {}

// SAFETY:
// - `HandshakerResult` is `Send` because it uniquely owns its arena and does
//   not use thread-local data.
unsafe impl ::std::marker::Send for HandshakerResult {}

impl ::protobuf::Proxied for HandshakerResult {
  type View<'msg> = HandshakerResultView<'msg>;
}

impl ::protobuf::__internal::SealedInternal for HandshakerResult {}

impl ::protobuf::MutProxied for HandshakerResult {
  type Mut<'msg> = HandshakerResultMut<'msg>;
}

#[derive(Copy, Clone)]
#[allow(dead_code)]
pub struct HandshakerResultView<'msg> {
  inner: ::protobuf::__internal::runtime::MessageViewInner<'msg, HandshakerResult>,
}

impl<'msg> ::protobuf::__internal::SealedInternal for HandshakerResultView<'msg> {}

impl<'msg> ::protobuf::MessageView<'msg> for HandshakerResultView<'msg> {
  type Message = HandshakerResult;
}

impl ::std::fmt::Debug for HandshakerResultView<'_> {
  fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
    write!(f, "{}", ::protobuf::__internal::runtime::debug_string(self))
  }
}

impl ::std::default::Default for HandshakerResultView<'_> {
  fn default() -> HandshakerResultView<'static> {
    ::protobuf::__internal::runtime::MessageViewInner::default().into()
  }
}

impl<'msg> From<::protobuf::__internal::runtime::MessageViewInner<'msg, HandshakerResult>> for HandshakerResultView<'msg> {
  fn from(inner: ::protobuf::__internal::runtime::MessageViewInner<'msg, HandshakerResult>) -> Self {
    Self { inner }
  }
}

#[allow(dead_code)]
impl<'msg> HandshakerResultView<'msg> {

  pub fn to_owned(&self) -> HandshakerResult {
    ::protobuf::IntoProxied::into_proxied(*self, ::protobuf::__internal::Private)
  }

  // application_protocol: optional string
  pub fn application_protocol(self) -> ::protobuf::View<'msg, ::protobuf::ProtoString> {
    let str_view = unsafe {
      self.inner.ptr().get_string_at_index(
        0, (b"").into()
      )
    };
    ::protobuf::ProtoStr::from_utf8_unchecked(unsafe { str_view.as_ref() })
  }

  // record_protocol: optional string
  pub fn record_protocol(self) -> ::protobuf::View<'msg, ::protobuf::ProtoString> {
    let str_view = unsafe {
      self.inner.ptr().get_string_at_index(
        1, (b"").into()
      )
    };
    ::protobuf::ProtoStr::from_utf8_unchecked(unsafe { str_view.as_ref() })
  }

  // key_data: optional bytes
  pub fn key_data(self) -> ::protobuf::View<'msg, ::protobuf::ProtoBytes> {
    let str_view = unsafe {
      self.inner.ptr().get_string_at_index(
        2, (b"").into()
      )
    };
    unsafe { str_view.as_ref() }
  }

  // peer_identity: optional message grpc.gcp.Identity
  pub fn has_peer_identity(self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(3)
    }
  }
  pub fn peer_identity_opt(self) -> ::std::option::Option<super::grpc_gcp_handshaker_proto::IdentityView<'msg>> {
    self.has_peer_identity().then(|| self.peer_identity())
  }
  pub fn peer_identity(self) -> super::grpc_gcp_handshaker_proto::IdentityView<'msg> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(3)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(super::grpc_gcp_handshaker_proto::IdentityView::default())
  }

  // local_identity: optional message grpc.gcp.Identity
  pub fn has_local_identity(self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(4)
    }
  }
  pub fn local_identity_opt(self) -> ::std::option::Option<super::grpc_gcp_handshaker_proto::IdentityView<'msg>> {
    self.has_local_identity().then(|| self.local_identity())
  }
  pub fn local_identity(self) -> super::grpc_gcp_handshaker_proto::IdentityView<'msg> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(4)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(super::grpc_gcp_handshaker_proto::IdentityView::default())
  }

  // keep_channel_open: optional bool
  pub fn keep_channel_open(self) -> bool {
    unsafe {
      // TODO: b/361751487: This .into() and .try_into() is only
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      // perfectly (and do an unchecked conversion for
      // i32->enum types, since even for closed enums we trust
      // upb to only return one of the named values).
      self.inner.ptr().get_bool_at_index(
        5, (false).into()
      ).try_into().unwrap()
    }
  }

  // peer_rpc_versions: optional message grpc.gcp.RpcProtocolVersions
  pub fn has_peer_rpc_versions(self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(6)
    }
  }
  pub fn peer_rpc_versions_opt(self) -> ::std::option::Option<super::grpc_gcp_transport_security_common_proto::RpcProtocolVersionsView<'msg>> {
    self.has_peer_rpc_versions().then(|| self.peer_rpc_versions())
  }
  pub fn peer_rpc_versions(self) -> super::grpc_gcp_transport_security_common_proto::RpcProtocolVersionsView<'msg> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(6)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(super::grpc_gcp_transport_security_common_proto::RpcProtocolVersionsView::default())
  }

  // max_frame_size: optional uint32
  pub fn max_frame_size(self) -> u32 {
    unsafe {
      // TODO: b/361751487: This .into() and .try_into() is only
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      // perfectly (and do an unchecked conversion for
      // i32->enum types, since even for closed enums we trust
      // upb to only return one of the named values).
      self.inner.ptr().get_u32_at_index(
        7, (0u32).into()
      ).try_into().unwrap()
    }
  }

  // transport_protocol: optional message grpc.gcp.NegotiatedTransportProtocol
  pub fn has_transport_protocol(self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(8)
    }
  }
  pub fn transport_protocol_opt(self) -> ::std::option::Option<super::grpc_gcp_transport_security_common_proto::NegotiatedTransportProtocolView<'msg>> {
    self.has_transport_protocol().then(|| self.transport_protocol())
  }
  pub fn transport_protocol(self) -> super::grpc_gcp_transport_security_common_proto::NegotiatedTransportProtocolView<'msg> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(8)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(super::grpc_gcp_transport_security_common_proto::NegotiatedTransportProtocolView::default())
  }

}

// SAFETY:
// - `HandshakerResultView` is `Sync` because it does not support mutation.
unsafe impl ::std::marker::Sync for HandshakerResultView<'_> {}

// SAFETY:
// - `HandshakerResultView` is `Send` because while its alive a `HandshakerResultMut` cannot.
// - `HandshakerResultView` does not use thread-local data.
unsafe impl ::std::marker::Send for HandshakerResultView<'_> {}

impl<'msg> ::protobuf::AsView for HandshakerResultView<'msg> {
  type Proxied = HandshakerResult;
  fn as_view(&self) -> ::protobuf::View<'msg, HandshakerResult> {
    *self
  }
}

impl<'msg> ::protobuf::IntoView<'msg> for HandshakerResultView<'msg> {
  fn into_view<'shorter>(self) -> HandshakerResultView<'shorter>
  where
      'msg: 'shorter {
    self
  }
}

impl<'msg> ::protobuf::IntoProxied<HandshakerResult> for HandshakerResultView<'msg> {
  fn into_proxied(self, _private: ::protobuf::__internal::Private) -> HandshakerResult {
    let mut dst = HandshakerResult::new();
    assert!(unsafe {
      dst.inner.ptr_mut().deep_copy(self.inner.ptr(), dst.inner.arena())
    });
    dst
  }
}

impl<'msg> ::protobuf::IntoProxied<HandshakerResult> for HandshakerResultMut<'msg> {
  fn into_proxied(self, _private: ::protobuf::__internal::Private) -> HandshakerResult {
    ::protobuf::IntoProxied::into_proxied(::protobuf::IntoView::into_view(self), _private)
  }
}

impl ::protobuf::__internal::EntityType for HandshakerResult {
    type Tag = ::protobuf::__internal::entity_tag::MessageTag;
}

impl<'msg> ::protobuf::__internal::EntityType for HandshakerResultView<'msg> {
    type Tag = ::protobuf::__internal::entity_tag::ViewProxyTag;
}

impl<'msg> ::protobuf::__internal::EntityType for HandshakerResultMut<'msg> {
    type Tag = ::protobuf::__internal::entity_tag::MutProxyTag;
}

#[allow(dead_code)]
#[allow(non_camel_case_types)]
pub struct HandshakerResultMut<'msg> {
  inner: ::protobuf::__internal::runtime::MessageMutInner<'msg, HandshakerResult>,
}

impl<'msg> ::protobuf::__internal::SealedInternal for HandshakerResultMut<'msg> {}

impl<'msg> ::protobuf::MessageMut<'msg> for HandshakerResultMut<'msg> {
  type Message = HandshakerResult;
}

impl ::std::fmt::Debug for HandshakerResultMut<'_> {
  fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
    write!(f, "{}", ::protobuf::__internal::runtime::debug_string(self))
  }
}

impl<'msg> From<::protobuf::__internal::runtime::MessageMutInner<'msg, HandshakerResult>> for HandshakerResultMut<'msg> {
  fn from(inner: ::protobuf::__internal::runtime::MessageMutInner<'msg, HandshakerResult>) -> Self {
    Self { inner }
  }
}

#[allow(dead_code)]
impl<'msg> HandshakerResultMut<'msg> {

  #[doc(hidden)]
  pub fn as_message_mut_inner(&mut self, _private: ::protobuf::__internal::Private)
    -> ::protobuf::__internal::runtime::MessageMutInner<'msg, HandshakerResult> {
    self.inner.reborrow()
  }

  pub fn to_owned(&self) -> HandshakerResult {
    ::protobuf::AsView::as_view(self).to_owned()
  }

  // application_protocol: optional string
  pub fn application_protocol(&self) -> ::protobuf::View<'_, ::protobuf::ProtoString> {
    let str_view = unsafe {
      self.inner.ptr().get_string_at_index(
        0, (b"").into()
      )
    };
    ::protobuf::ProtoStr::from_utf8_unchecked(unsafe { str_view.as_ref() })
  }
  pub fn set_application_protocol(&mut self, val: impl ::protobuf::IntoProxied<::protobuf::ProtoString>) {
    unsafe {
      ::protobuf::__internal::runtime::message_set_string_field(
        ::protobuf::AsMut::as_mut(self).inner,
        0,
        val);
    }
  }

  // record_protocol: optional string
  pub fn record_protocol(&self) -> ::protobuf::View<'_, ::protobuf::ProtoString> {
    let str_view = unsafe {
      self.inner.ptr().get_string_at_index(
        1, (b"").into()
      )
    };
    ::protobuf::ProtoStr::from_utf8_unchecked(unsafe { str_view.as_ref() })
  }
  pub fn set_record_protocol(&mut self, val: impl ::protobuf::IntoProxied<::protobuf::ProtoString>) {
    unsafe {
      ::protobuf::__internal::runtime::message_set_string_field(
        ::protobuf::AsMut::as_mut(self).inner,
        1,
        val);
    }
  }

  // key_data: optional bytes
  pub fn key_data(&self) -> ::protobuf::View<'_, ::protobuf::ProtoBytes> {
    let str_view = unsafe {
      self.inner.ptr().get_string_at_index(
        2, (b"").into()
      )
    };
    unsafe { str_view.as_ref() }
  }
  pub fn set_key_data(&mut self, val: impl ::protobuf::IntoProxied<::protobuf::ProtoBytes>) {
    unsafe {
      ::protobuf::__internal::runtime::message_set_bytes_field(
        ::protobuf::AsMut::as_mut(self).inner,
        2,
        val);
    }
  }

  // peer_identity: optional message grpc.gcp.Identity
  pub fn has_peer_identity(&self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(3)
    }
  }
  pub fn clear_peer_identity(&mut self) {
    unsafe {
      self.inner.ptr().clear_field_at_index(
        3
      );
    }
  }
  pub fn peer_identity_opt(&self) -> ::std::option::Option<super::grpc_gcp_handshaker_proto::IdentityView<'_>> {
    self.has_peer_identity().then(|| self.peer_identity())
  }
  pub fn peer_identity(&self) -> super::grpc_gcp_handshaker_proto::IdentityView<'_> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(3)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(super::grpc_gcp_handshaker_proto::IdentityView::default())
  }
  pub fn peer_identity_mut(&mut self) -> super::grpc_gcp_handshaker_proto::IdentityMut<'_> {
     let ptr = unsafe {
       self.inner.ptr_mut().get_or_create_mutable_message_at_index(
         3, self.inner.arena()
       ).unwrap()
     };
     ::protobuf::__internal::runtime::MessageMutInner::from_parent(
         self.as_message_mut_inner(::protobuf::__internal::Private),
         ptr
     ).into()
  }
  pub fn set_peer_identity(&mut self,
    val: impl ::protobuf::IntoProxied<super::grpc_gcp_handshaker_proto::Identity>) {

    unsafe {
      ::protobuf::__internal::runtime::message_set_sub_message(
        ::protobuf::AsMut::as_mut(self).inner,
        3,
        val
      );
    }
  }

  // local_identity: optional message grpc.gcp.Identity
  pub fn has_local_identity(&self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(4)
    }
  }
  pub fn clear_local_identity(&mut self) {
    unsafe {
      self.inner.ptr().clear_field_at_index(
        4
      );
    }
  }
  pub fn local_identity_opt(&self) -> ::std::option::Option<super::grpc_gcp_handshaker_proto::IdentityView<'_>> {
    self.has_local_identity().then(|| self.local_identity())
  }
  pub fn local_identity(&self) -> super::grpc_gcp_handshaker_proto::IdentityView<'_> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(4)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(super::grpc_gcp_handshaker_proto::IdentityView::default())
  }
  pub fn local_identity_mut(&mut self) -> super::grpc_gcp_handshaker_proto::IdentityMut<'_> {
     let ptr = unsafe {
       self.inner.ptr_mut().get_or_create_mutable_message_at_index(
         4, self.inner.arena()
       ).unwrap()
     };
     ::protobuf::__internal::runtime::MessageMutInner::from_parent(
         self.as_message_mut_inner(::protobuf::__internal::Private),
         ptr
     ).into()
  }
  pub fn set_local_identity(&mut self,
    val: impl ::protobuf::IntoProxied<super::grpc_gcp_handshaker_proto::Identity>) {

    unsafe {
      ::protobuf::__internal::runtime::message_set_sub_message(
        ::protobuf::AsMut::as_mut(self).inner,
        4,
        val
      );
    }
  }

  // keep_channel_open: optional bool
  pub fn keep_channel_open(&self) -> bool {
    unsafe {
      // TODO: b/361751487: This .into() and .try_into() is only
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      // perfectly (and do an unchecked conversion for
      // i32->enum types, since even for closed enums we trust
      // upb to only return one of the named values).
      self.inner.ptr().get_bool_at_index(
        5, (false).into()
      ).try_into().unwrap()
    }
  }
  pub fn set_keep_channel_open(&mut self, val: bool) {
    unsafe {
      // TODO: b/361751487: This .into() is only here
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      //perfectly.
      self.inner.ptr_mut().set_base_field_bool_at_index(
        5, val.into()
      )
    }
  }

  // peer_rpc_versions: optional message grpc.gcp.RpcProtocolVersions
  pub fn has_peer_rpc_versions(&self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(6)
    }
  }
  pub fn clear_peer_rpc_versions(&mut self) {
    unsafe {
      self.inner.ptr().clear_field_at_index(
        6
      );
    }
  }
  pub fn peer_rpc_versions_opt(&self) -> ::std::option::Option<super::grpc_gcp_transport_security_common_proto::RpcProtocolVersionsView<'_>> {
    self.has_peer_rpc_versions().then(|| self.peer_rpc_versions())
  }
  pub fn peer_rpc_versions(&self) -> super::grpc_gcp_transport_security_common_proto::RpcProtocolVersionsView<'_> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(6)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(super::grpc_gcp_transport_security_common_proto::RpcProtocolVersionsView::default())
  }
  pub fn peer_rpc_versions_mut(&mut self) -> super::grpc_gcp_transport_security_common_proto::RpcProtocolVersionsMut<'_> {
     let ptr = unsafe {
       self.inner.ptr_mut().get_or_create_mutable_message_at_index(
         6, self.inner.arena()
       ).unwrap()
     };
     ::protobuf::__internal::runtime::MessageMutInner::from_parent(
         self.as_message_mut_inner(::protobuf::__internal::Private),
         ptr
     ).into()
  }
  pub fn set_peer_rpc_versions(&mut self,
    val: impl ::protobuf::IntoProxied<super::grpc_gcp_transport_security_common_proto::RpcProtocolVersions>) {

    unsafe {
      ::protobuf::__internal::runtime::message_set_sub_message(
        ::protobuf::AsMut::as_mut(self).inner,
        6,
        val
      );
    }
  }

  // max_frame_size: optional uint32
  pub fn max_frame_size(&self) -> u32 {
    unsafe {
      // TODO: b/361751487: This .into() and .try_into() is only
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      // perfectly (and do an unchecked conversion for
      // i32->enum types, since even for closed enums we trust
      // upb to only return one of the named values).
      self.inner.ptr().get_u32_at_index(
        7, (0u32).into()
      ).try_into().unwrap()
    }
  }
  pub fn set_max_frame_size(&mut self, val: u32) {
    unsafe {
      // TODO: b/361751487: This .into() is only here
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      //perfectly.
      self.inner.ptr_mut().set_base_field_u32_at_index(
        7, val.into()
      )
    }
  }

  // transport_protocol: optional message grpc.gcp.NegotiatedTransportProtocol
  pub fn has_transport_protocol(&self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(8)
    }
  }
  pub fn clear_transport_protocol(&mut self) {
    unsafe {
      self.inner.ptr().clear_field_at_index(
        8
      );
    }
  }
  pub fn transport_protocol_opt(&self) -> ::std::option::Option<super::grpc_gcp_transport_security_common_proto::NegotiatedTransportProtocolView<'_>> {
    self.has_transport_protocol().then(|| self.transport_protocol())
  }
  pub fn transport_protocol(&self) -> super::grpc_gcp_transport_security_common_proto::NegotiatedTransportProtocolView<'_> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(8)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(super::grpc_gcp_transport_security_common_proto::NegotiatedTransportProtocolView::default())
  }
  pub fn transport_protocol_mut(&mut self) -> super::grpc_gcp_transport_security_common_proto::NegotiatedTransportProtocolMut<'_> {
     let ptr = unsafe {
       self.inner.ptr_mut().get_or_create_mutable_message_at_index(
         8, self.inner.arena()
       ).unwrap()
     };
     ::protobuf::__internal::runtime::MessageMutInner::from_parent(
         self.as_message_mut_inner(::protobuf::__internal::Private),
         ptr
     ).into()
  }
  pub fn set_transport_protocol(&mut self,
    val: impl ::protobuf::IntoProxied<super::grpc_gcp_transport_security_common_proto::NegotiatedTransportProtocol>) {

    unsafe {
      ::protobuf::__internal::runtime::message_set_sub_message(
        ::protobuf::AsMut::as_mut(self).inner,
        8,
        val
      );
    }
  }

}

// SAFETY:
// - `HandshakerResultMut` does not perform any shared mutation.
unsafe impl ::std::marker::Send for HandshakerResultMut<'_> {}

// SAFETY:
// - `HandshakerResultMut` does not perform any shared mutation.
unsafe impl ::std::marker::Sync for HandshakerResultMut<'_> {}

impl<'msg> ::protobuf::AsView for HandshakerResultMut<'msg> {
  type Proxied = HandshakerResult;
  fn as_view(&self) -> ::protobuf::View<'_, HandshakerResult> {
    self.inner.as_view().into()
  }
}

impl<'msg> ::protobuf::IntoView<'msg> for HandshakerResultMut<'msg> {
  fn into_view<'shorter>(self) -> ::protobuf::View<'shorter, HandshakerResult>
  where
      'msg: 'shorter {
    self.inner.as_view().into()
  }
}

impl<'msg> ::protobuf::AsMut for HandshakerResultMut<'msg> {
  type MutProxied = HandshakerResult;
  fn as_mut(&mut self) -> HandshakerResultMut<'msg> {
    self.inner.reborrow().into()
  }
}

impl<'msg> ::protobuf::IntoMut<'msg> for HandshakerResultMut<'msg> {
  fn into_mut<'shorter>(self) -> HandshakerResultMut<'shorter>
  where
      'msg: 'shorter {
    self
  }
}

#[allow(dead_code)]
impl HandshakerResult {
  pub fn new() -> Self {
    Self { inner: ::protobuf::__internal::runtime::OwnedMessageInner::<Self>::new() }
  }


  #[doc(hidden)]
  pub fn as_message_mut_inner(&mut self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessageMutInner<'_, HandshakerResult> {
    ::protobuf::__internal::runtime::MessageMutInner::mut_of_owned(&mut self.inner)
  }

  pub fn as_view(&self) -> HandshakerResultView<'_> {
    ::protobuf::__internal::runtime::MessageViewInner::view_of_owned(&self.inner).into()
  }

  pub fn as_mut(&mut self) -> HandshakerResultMut<'_> {
    ::protobuf::__internal::runtime::MessageMutInner::mut_of_owned(&mut self.inner).into()
  }

  // application_protocol: optional string
  pub fn application_protocol(&self) -> ::protobuf::View<'_, ::protobuf::ProtoString> {
    let str_view = unsafe {
      self.inner.ptr().get_string_at_index(
        0, (b"").into()
      )
    };
    ::protobuf::ProtoStr::from_utf8_unchecked(unsafe { str_view.as_ref() })
  }
  pub fn set_application_protocol(&mut self, val: impl ::protobuf::IntoProxied<::protobuf::ProtoString>) {
    unsafe {
      ::protobuf::__internal::runtime::message_set_string_field(
        ::protobuf::AsMut::as_mut(self).inner,
        0,
        val);
    }
  }

  // record_protocol: optional string
  pub fn record_protocol(&self) -> ::protobuf::View<'_, ::protobuf::ProtoString> {
    let str_view = unsafe {
      self.inner.ptr().get_string_at_index(
        1, (b"").into()
      )
    };
    ::protobuf::ProtoStr::from_utf8_unchecked(unsafe { str_view.as_ref() })
  }
  pub fn set_record_protocol(&mut self, val: impl ::protobuf::IntoProxied<::protobuf::ProtoString>) {
    unsafe {
      ::protobuf::__internal::runtime::message_set_string_field(
        ::protobuf::AsMut::as_mut(self).inner,
        1,
        val);
    }
  }

  // key_data: optional bytes
  pub fn key_data(&self) -> ::protobuf::View<'_, ::protobuf::ProtoBytes> {
    let str_view = unsafe {
      self.inner.ptr().get_string_at_index(
        2, (b"").into()
      )
    };
    unsafe { str_view.as_ref() }
  }
  pub fn set_key_data(&mut self, val: impl ::protobuf::IntoProxied<::protobuf::ProtoBytes>) {
    unsafe {
      ::protobuf::__internal::runtime::message_set_bytes_field(
        ::protobuf::AsMut::as_mut(self).inner,
        2,
        val);
    }
  }

  // peer_identity: optional message grpc.gcp.Identity
  pub fn has_peer_identity(&self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(3)
    }
  }
  pub fn clear_peer_identity(&mut self) {
    unsafe {
      self.inner.ptr().clear_field_at_index(
        3
      );
    }
  }
  pub fn peer_identity_opt(&self) -> ::std::option::Option<super::grpc_gcp_handshaker_proto::IdentityView<'_>> {
    self.has_peer_identity().then(|| self.peer_identity())
  }
  pub fn peer_identity(&self) -> super::grpc_gcp_handshaker_proto::IdentityView<'_> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(3)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(super::grpc_gcp_handshaker_proto::IdentityView::default())
  }
  pub fn peer_identity_mut(&mut self) -> super::grpc_gcp_handshaker_proto::IdentityMut<'_> {
     let ptr = unsafe {
       self.inner.ptr_mut().get_or_create_mutable_message_at_index(
         3, self.inner.arena()
       ).unwrap()
     };
     ::protobuf::__internal::runtime::MessageMutInner::from_parent(
         self.as_message_mut_inner(::protobuf::__internal::Private),
         ptr
     ).into()
  }
  pub fn set_peer_identity(&mut self,
    val: impl ::protobuf::IntoProxied<super::grpc_gcp_handshaker_proto::Identity>) {

    unsafe {
      ::protobuf::__internal::runtime::message_set_sub_message(
        ::protobuf::AsMut::as_mut(self).inner,
        3,
        val
      );
    }
  }

  // local_identity: optional message grpc.gcp.Identity
  pub fn has_local_identity(&self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(4)
    }
  }
  pub fn clear_local_identity(&mut self) {
    unsafe {
      self.inner.ptr().clear_field_at_index(
        4
      );
    }
  }
  pub fn local_identity_opt(&self) -> ::std::option::Option<super::grpc_gcp_handshaker_proto::IdentityView<'_>> {
    self.has_local_identity().then(|| self.local_identity())
  }
  pub fn local_identity(&self) -> super::grpc_gcp_handshaker_proto::IdentityView<'_> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(4)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(super::grpc_gcp_handshaker_proto::IdentityView::default())
  }
  pub fn local_identity_mut(&mut self) -> super::grpc_gcp_handshaker_proto::IdentityMut<'_> {
     let ptr = unsafe {
       self.inner.ptr_mut().get_or_create_mutable_message_at_index(
         4, self.inner.arena()
       ).unwrap()
     };
     ::protobuf::__internal::runtime::MessageMutInner::from_parent(
         self.as_message_mut_inner(::protobuf::__internal::Private),
         ptr
     ).into()
  }
  pub fn set_local_identity(&mut self,
    val: impl ::protobuf::IntoProxied<super::grpc_gcp_handshaker_proto::Identity>) {

    unsafe {
      ::protobuf::__internal::runtime::message_set_sub_message(
        ::protobuf::AsMut::as_mut(self).inner,
        4,
        val
      );
    }
  }

  // keep_channel_open: optional bool
  pub fn keep_channel_open(&self) -> bool {
    unsafe {
      // TODO: b/361751487: This .into() and .try_into() is only
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      // perfectly (and do an unchecked conversion for
      // i32->enum types, since even for closed enums we trust
      // upb to only return one of the named values).
      self.inner.ptr().get_bool_at_index(
        5, (false).into()
      ).try_into().unwrap()
    }
  }
  pub fn set_keep_channel_open(&mut self, val: bool) {
    unsafe {
      // TODO: b/361751487: This .into() is only here
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      //perfectly.
      self.inner.ptr_mut().set_base_field_bool_at_index(
        5, val.into()
      )
    }
  }

  // peer_rpc_versions: optional message grpc.gcp.RpcProtocolVersions
  pub fn has_peer_rpc_versions(&self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(6)
    }
  }
  pub fn clear_peer_rpc_versions(&mut self) {
    unsafe {
      self.inner.ptr().clear_field_at_index(
        6
      );
    }
  }
  pub fn peer_rpc_versions_opt(&self) -> ::std::option::Option<super::grpc_gcp_transport_security_common_proto::RpcProtocolVersionsView<'_>> {
    self.has_peer_rpc_versions().then(|| self.peer_rpc_versions())
  }
  pub fn peer_rpc_versions(&self) -> super::grpc_gcp_transport_security_common_proto::RpcProtocolVersionsView<'_> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(6)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(super::grpc_gcp_transport_security_common_proto::RpcProtocolVersionsView::default())
  }
  pub fn peer_rpc_versions_mut(&mut self) -> super::grpc_gcp_transport_security_common_proto::RpcProtocolVersionsMut<'_> {
     let ptr = unsafe {
       self.inner.ptr_mut().get_or_create_mutable_message_at_index(
         6, self.inner.arena()
       ).unwrap()
     };
     ::protobuf::__internal::runtime::MessageMutInner::from_parent(
         self.as_message_mut_inner(::protobuf::__internal::Private),
         ptr
     ).into()
  }
  pub fn set_peer_rpc_versions(&mut self,
    val: impl ::protobuf::IntoProxied<super::grpc_gcp_transport_security_common_proto::RpcProtocolVersions>) {

    unsafe {
      ::protobuf::__internal::runtime::message_set_sub_message(
        ::protobuf::AsMut::as_mut(self).inner,
        6,
        val
      );
    }
  }

  // max_frame_size: optional uint32
  pub fn max_frame_size(&self) -> u32 {
    unsafe {
      // TODO: b/361751487: This .into() and .try_into() is only
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      // perfectly (and do an unchecked conversion for
      // i32->enum types, since even for closed enums we trust
      // upb to only return one of the named values).
      self.inner.ptr().get_u32_at_index(
        7, (0u32).into()
      ).try_into().unwrap()
    }
  }
  pub fn set_max_frame_size(&mut self, val: u32) {
    unsafe {
      // TODO: b/361751487: This .into() is only here
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      //perfectly.
      self.inner.ptr_mut().set_base_field_u32_at_index(
        7, val.into()
      )
    }
  }

  // transport_protocol: optional message grpc.gcp.NegotiatedTransportProtocol
  pub fn has_transport_protocol(&self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(8)
    }
  }
  pub fn clear_transport_protocol(&mut self) {
    unsafe {
      self.inner.ptr().clear_field_at_index(
        8
      );
    }
  }
  pub fn transport_protocol_opt(&self) -> ::std::option::Option<super::grpc_gcp_transport_security_common_proto::NegotiatedTransportProtocolView<'_>> {
    self.has_transport_protocol().then(|| self.transport_protocol())
  }
  pub fn transport_protocol(&self) -> super::grpc_gcp_transport_security_common_proto::NegotiatedTransportProtocolView<'_> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(8)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(super::grpc_gcp_transport_security_common_proto::NegotiatedTransportProtocolView::default())
  }
  pub fn transport_protocol_mut(&mut self) -> super::grpc_gcp_transport_security_common_proto::NegotiatedTransportProtocolMut<'_> {
     let ptr = unsafe {
       self.inner.ptr_mut().get_or_create_mutable_message_at_index(
         8, self.inner.arena()
       ).unwrap()
     };
     ::protobuf::__internal::runtime::MessageMutInner::from_parent(
         self.as_message_mut_inner(::protobuf::__internal::Private),
         ptr
     ).into()
  }
  pub fn set_transport_protocol(&mut self,
    val: impl ::protobuf::IntoProxied<super::grpc_gcp_transport_security_common_proto::NegotiatedTransportProtocol>) {

    unsafe {
      ::protobuf::__internal::runtime::message_set_sub_message(
        ::protobuf::AsMut::as_mut(self).inner,
        8,
        val
      );
    }
  }

}  // impl HandshakerResult

impl ::std::ops::Drop for HandshakerResult {
  #[inline]
  fn drop(&mut self) {
  }
}

impl ::std::clone::Clone for HandshakerResult {
  fn clone(&self) -> Self {
    self.as_view().to_owned()
  }
}

impl ::protobuf::AsView for HandshakerResult {
  type Proxied = Self;
  fn as_view(&self) -> HandshakerResultView<'_> {
    self.as_view()
  }
}

impl ::protobuf::AsMut for HandshakerResult {
  type MutProxied = Self;
  fn as_mut(&mut self) -> HandshakerResultMut<'_> {
    self.as_mut()
  }
}

unsafe impl ::protobuf::__internal::runtime::AssociatedMiniTable for HandshakerResult {
  fn mini_table() -> ::protobuf::__internal::runtime::MiniTablePtr {
    static ONCE_LOCK: ::std::sync::OnceLock<::protobuf::__internal::runtime::MiniTableInitPtr> =
        ::std::sync::OnceLock::new();
    unsafe {
      ONCE_LOCK.get_or_init(|| {
        super::grpc_gcp_handshaker_proto::grpc__gcp__HandshakerResult_msg_init.0 =
            ::protobuf::__internal::runtime::build_mini_table("$1X1X0P33/P3)P3");
        ::protobuf::__internal::runtime::link_mini_table(
            super::grpc_gcp_handshaker_proto::grpc__gcp__HandshakerResult_msg_init.0, &[<super::grpc_gcp_handshaker_proto::Identity as ::protobuf::__internal::runtime::AssociatedMiniTable>::mini_table(),
            <super::grpc_gcp_handshaker_proto::Identity as ::protobuf::__internal::runtime::AssociatedMiniTable>::mini_table(),
            <super::grpc_gcp_transport_security_common_proto::RpcProtocolVersions as ::protobuf::__internal::runtime::AssociatedMiniTable>::mini_table(),
            <super::grpc_gcp_transport_security_common_proto::NegotiatedTransportProtocol as ::protobuf::__internal::runtime::AssociatedMiniTable>::mini_table(),
            ], &[]);
        ::protobuf::__internal::runtime::MiniTableInitPtr(super::grpc_gcp_handshaker_proto::grpc__gcp__HandshakerResult_msg_init.0)
      }).0
    }
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetArena for HandshakerResult {
  fn get_arena(&mut self, _private: ::protobuf::__internal::Private) -> &::protobuf::__internal::runtime::Arena {
    self.inner.arena()
  }
}

unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtrMut for HandshakerResult {
  type Msg = HandshakerResult;
  fn get_ptr_mut(&mut self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<HandshakerResult> {
    self.inner.ptr_mut()
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtr for HandshakerResult {
  type Msg = HandshakerResult;
  fn get_ptr(&self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<HandshakerResult> {
    self.inner.ptr()
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtrMut for HandshakerResultMut<'_> {
  type Msg = HandshakerResult;
  fn get_ptr_mut(&mut self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<HandshakerResult> {
    self.inner.ptr_mut()
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtr for HandshakerResultMut<'_> {
  type Msg = HandshakerResult;
  fn get_ptr(&self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<HandshakerResult> {
    self.inner.ptr()
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtr for HandshakerResultView<'_> {
  type Msg = HandshakerResult;
  fn get_ptr(&self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<HandshakerResult> {
    self.inner.ptr()
  }
}

unsafe impl ::protobuf::__internal::runtime::UpbGetArena for HandshakerResultMut<'_> {
  fn get_arena(&mut self, _private: ::protobuf::__internal::Private) -> &::protobuf::__internal::runtime::Arena {
    self.inner.arena()
  }
}



// This variable must not be referenced except by protobuf generated
// code.
pub(crate) static mut grpc__gcp__HandshakerStatus_msg_init: ::protobuf::__internal::runtime::MiniTableInitPtr =
    ::protobuf::__internal::runtime::MiniTableInitPtr(::protobuf::__internal::runtime::MiniTablePtr::dangling());
#[allow(non_camel_case_types)]
pub struct HandshakerStatus {
  inner: ::protobuf::__internal::runtime::OwnedMessageInner<HandshakerStatus>
}

impl ::protobuf::Message for HandshakerStatus {
  type MessageView<'msg> = HandshakerStatusView<'msg>;
  type MessageMut<'msg> = HandshakerStatusMut<'msg>;
}

impl ::std::default::Default for HandshakerStatus {
  fn default() -> Self {
    Self::new()
  }
}

impl ::std::fmt::Debug for HandshakerStatus {
  fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
    write!(f, "{}", ::protobuf::__internal::runtime::debug_string(self))
  }
}

// SAFETY:
// - `HandshakerStatus` is `Sync` because it does not implement interior mutability.
//    Neither does `HandshakerStatusMut`.
unsafe impl ::std::marker::Sync for HandshakerStatus {}

// SAFETY:
// - `HandshakerStatus` is `Send` because it uniquely owns its arena and does
//   not use thread-local data.
unsafe impl ::std::marker::Send for HandshakerStatus {}

impl ::protobuf::Proxied for HandshakerStatus {
  type View<'msg> = HandshakerStatusView<'msg>;
}

impl ::protobuf::__internal::SealedInternal for HandshakerStatus {}

impl ::protobuf::MutProxied for HandshakerStatus {
  type Mut<'msg> = HandshakerStatusMut<'msg>;
}

#[derive(Copy, Clone)]
#[allow(dead_code)]
pub struct HandshakerStatusView<'msg> {
  inner: ::protobuf::__internal::runtime::MessageViewInner<'msg, HandshakerStatus>,
}

impl<'msg> ::protobuf::__internal::SealedInternal for HandshakerStatusView<'msg> {}

impl<'msg> ::protobuf::MessageView<'msg> for HandshakerStatusView<'msg> {
  type Message = HandshakerStatus;
}

impl ::std::fmt::Debug for HandshakerStatusView<'_> {
  fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
    write!(f, "{}", ::protobuf::__internal::runtime::debug_string(self))
  }
}

impl ::std::default::Default for HandshakerStatusView<'_> {
  fn default() -> HandshakerStatusView<'static> {
    ::protobuf::__internal::runtime::MessageViewInner::default().into()
  }
}

impl<'msg> From<::protobuf::__internal::runtime::MessageViewInner<'msg, HandshakerStatus>> for HandshakerStatusView<'msg> {
  fn from(inner: ::protobuf::__internal::runtime::MessageViewInner<'msg, HandshakerStatus>) -> Self {
    Self { inner }
  }
}

#[allow(dead_code)]
impl<'msg> HandshakerStatusView<'msg> {

  pub fn to_owned(&self) -> HandshakerStatus {
    ::protobuf::IntoProxied::into_proxied(*self, ::protobuf::__internal::Private)
  }

  // code: optional uint32
  pub fn code(self) -> u32 {
    unsafe {
      // TODO: b/361751487: This .into() and .try_into() is only
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      // perfectly (and do an unchecked conversion for
      // i32->enum types, since even for closed enums we trust
      // upb to only return one of the named values).
      self.inner.ptr().get_u32_at_index(
        0, (0u32).into()
      ).try_into().unwrap()
    }
  }

  // details: optional string
  pub fn details(self) -> ::protobuf::View<'msg, ::protobuf::ProtoString> {
    let str_view = unsafe {
      self.inner.ptr().get_string_at_index(
        1, (b"").into()
      )
    };
    ::protobuf::ProtoStr::from_utf8_unchecked(unsafe { str_view.as_ref() })
  }

}

// SAFETY:
// - `HandshakerStatusView` is `Sync` because it does not support mutation.
unsafe impl ::std::marker::Sync for HandshakerStatusView<'_> {}

// SAFETY:
// - `HandshakerStatusView` is `Send` because while its alive a `HandshakerStatusMut` cannot.
// - `HandshakerStatusView` does not use thread-local data.
unsafe impl ::std::marker::Send for HandshakerStatusView<'_> {}

impl<'msg> ::protobuf::AsView for HandshakerStatusView<'msg> {
  type Proxied = HandshakerStatus;
  fn as_view(&self) -> ::protobuf::View<'msg, HandshakerStatus> {
    *self
  }
}

impl<'msg> ::protobuf::IntoView<'msg> for HandshakerStatusView<'msg> {
  fn into_view<'shorter>(self) -> HandshakerStatusView<'shorter>
  where
      'msg: 'shorter {
    self
  }
}

impl<'msg> ::protobuf::IntoProxied<HandshakerStatus> for HandshakerStatusView<'msg> {
  fn into_proxied(self, _private: ::protobuf::__internal::Private) -> HandshakerStatus {
    let mut dst = HandshakerStatus::new();
    assert!(unsafe {
      dst.inner.ptr_mut().deep_copy(self.inner.ptr(), dst.inner.arena())
    });
    dst
  }
}

impl<'msg> ::protobuf::IntoProxied<HandshakerStatus> for HandshakerStatusMut<'msg> {
  fn into_proxied(self, _private: ::protobuf::__internal::Private) -> HandshakerStatus {
    ::protobuf::IntoProxied::into_proxied(::protobuf::IntoView::into_view(self), _private)
  }
}

impl ::protobuf::__internal::EntityType for HandshakerStatus {
    type Tag = ::protobuf::__internal::entity_tag::MessageTag;
}

impl<'msg> ::protobuf::__internal::EntityType for HandshakerStatusView<'msg> {
    type Tag = ::protobuf::__internal::entity_tag::ViewProxyTag;
}

impl<'msg> ::protobuf::__internal::EntityType for HandshakerStatusMut<'msg> {
    type Tag = ::protobuf::__internal::entity_tag::MutProxyTag;
}

#[allow(dead_code)]
#[allow(non_camel_case_types)]
pub struct HandshakerStatusMut<'msg> {
  inner: ::protobuf::__internal::runtime::MessageMutInner<'msg, HandshakerStatus>,
}

impl<'msg> ::protobuf::__internal::SealedInternal for HandshakerStatusMut<'msg> {}

impl<'msg> ::protobuf::MessageMut<'msg> for HandshakerStatusMut<'msg> {
  type Message = HandshakerStatus;
}

impl ::std::fmt::Debug for HandshakerStatusMut<'_> {
  fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
    write!(f, "{}", ::protobuf::__internal::runtime::debug_string(self))
  }
}

impl<'msg> From<::protobuf::__internal::runtime::MessageMutInner<'msg, HandshakerStatus>> for HandshakerStatusMut<'msg> {
  fn from(inner: ::protobuf::__internal::runtime::MessageMutInner<'msg, HandshakerStatus>) -> Self {
    Self { inner }
  }
}

#[allow(dead_code)]
impl<'msg> HandshakerStatusMut<'msg> {

  #[doc(hidden)]
  pub fn as_message_mut_inner(&mut self, _private: ::protobuf::__internal::Private)
    -> ::protobuf::__internal::runtime::MessageMutInner<'msg, HandshakerStatus> {
    self.inner.reborrow()
  }

  pub fn to_owned(&self) -> HandshakerStatus {
    ::protobuf::AsView::as_view(self).to_owned()
  }

  // code: optional uint32
  pub fn code(&self) -> u32 {
    unsafe {
      // TODO: b/361751487: This .into() and .try_into() is only
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      // perfectly (and do an unchecked conversion for
      // i32->enum types, since even for closed enums we trust
      // upb to only return one of the named values).
      self.inner.ptr().get_u32_at_index(
        0, (0u32).into()
      ).try_into().unwrap()
    }
  }
  pub fn set_code(&mut self, val: u32) {
    unsafe {
      // TODO: b/361751487: This .into() is only here
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      //perfectly.
      self.inner.ptr_mut().set_base_field_u32_at_index(
        0, val.into()
      )
    }
  }

  // details: optional string
  pub fn details(&self) -> ::protobuf::View<'_, ::protobuf::ProtoString> {
    let str_view = unsafe {
      self.inner.ptr().get_string_at_index(
        1, (b"").into()
      )
    };
    ::protobuf::ProtoStr::from_utf8_unchecked(unsafe { str_view.as_ref() })
  }
  pub fn set_details(&mut self, val: impl ::protobuf::IntoProxied<::protobuf::ProtoString>) {
    unsafe {
      ::protobuf::__internal::runtime::message_set_string_field(
        ::protobuf::AsMut::as_mut(self).inner,
        1,
        val);
    }
  }

}

// SAFETY:
// - `HandshakerStatusMut` does not perform any shared mutation.
unsafe impl ::std::marker::Send for HandshakerStatusMut<'_> {}

// SAFETY:
// - `HandshakerStatusMut` does not perform any shared mutation.
unsafe impl ::std::marker::Sync for HandshakerStatusMut<'_> {}

impl<'msg> ::protobuf::AsView for HandshakerStatusMut<'msg> {
  type Proxied = HandshakerStatus;
  fn as_view(&self) -> ::protobuf::View<'_, HandshakerStatus> {
    self.inner.as_view().into()
  }
}

impl<'msg> ::protobuf::IntoView<'msg> for HandshakerStatusMut<'msg> {
  fn into_view<'shorter>(self) -> ::protobuf::View<'shorter, HandshakerStatus>
  where
      'msg: 'shorter {
    self.inner.as_view().into()
  }
}

impl<'msg> ::protobuf::AsMut for HandshakerStatusMut<'msg> {
  type MutProxied = HandshakerStatus;
  fn as_mut(&mut self) -> HandshakerStatusMut<'msg> {
    self.inner.reborrow().into()
  }
}

impl<'msg> ::protobuf::IntoMut<'msg> for HandshakerStatusMut<'msg> {
  fn into_mut<'shorter>(self) -> HandshakerStatusMut<'shorter>
  where
      'msg: 'shorter {
    self
  }
}

#[allow(dead_code)]
impl HandshakerStatus {
  pub fn new() -> Self {
    Self { inner: ::protobuf::__internal::runtime::OwnedMessageInner::<Self>::new() }
  }


  #[doc(hidden)]
  pub fn as_message_mut_inner(&mut self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessageMutInner<'_, HandshakerStatus> {
    ::protobuf::__internal::runtime::MessageMutInner::mut_of_owned(&mut self.inner)
  }

  pub fn as_view(&self) -> HandshakerStatusView<'_> {
    ::protobuf::__internal::runtime::MessageViewInner::view_of_owned(&self.inner).into()
  }

  pub fn as_mut(&mut self) -> HandshakerStatusMut<'_> {
    ::protobuf::__internal::runtime::MessageMutInner::mut_of_owned(&mut self.inner).into()
  }

  // code: optional uint32
  pub fn code(&self) -> u32 {
    unsafe {
      // TODO: b/361751487: This .into() and .try_into() is only
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      // perfectly (and do an unchecked conversion for
      // i32->enum types, since even for closed enums we trust
      // upb to only return one of the named values).
      self.inner.ptr().get_u32_at_index(
        0, (0u32).into()
      ).try_into().unwrap()
    }
  }
  pub fn set_code(&mut self, val: u32) {
    unsafe {
      // TODO: b/361751487: This .into() is only here
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      //perfectly.
      self.inner.ptr_mut().set_base_field_u32_at_index(
        0, val.into()
      )
    }
  }

  // details: optional string
  pub fn details(&self) -> ::protobuf::View<'_, ::protobuf::ProtoString> {
    let str_view = unsafe {
      self.inner.ptr().get_string_at_index(
        1, (b"").into()
      )
    };
    ::protobuf::ProtoStr::from_utf8_unchecked(unsafe { str_view.as_ref() })
  }
  pub fn set_details(&mut self, val: impl ::protobuf::IntoProxied<::protobuf::ProtoString>) {
    unsafe {
      ::protobuf::__internal::runtime::message_set_string_field(
        ::protobuf::AsMut::as_mut(self).inner,
        1,
        val);
    }
  }

}  // impl HandshakerStatus

impl ::std::ops::Drop for HandshakerStatus {
  #[inline]
  fn drop(&mut self) {
  }
}

impl ::std::clone::Clone for HandshakerStatus {
  fn clone(&self) -> Self {
    self.as_view().to_owned()
  }
}

impl ::protobuf::AsView for HandshakerStatus {
  type Proxied = Self;
  fn as_view(&self) -> HandshakerStatusView<'_> {
    self.as_view()
  }
}

impl ::protobuf::AsMut for HandshakerStatus {
  type MutProxied = Self;
  fn as_mut(&mut self) -> HandshakerStatusMut<'_> {
    self.as_mut()
  }
}

unsafe impl ::protobuf::__internal::runtime::AssociatedMiniTable for HandshakerStatus {
  fn mini_table() -> ::protobuf::__internal::runtime::MiniTablePtr {
    static ONCE_LOCK: ::std::sync::OnceLock<::protobuf::__internal::runtime::MiniTableInitPtr> =
        ::std::sync::OnceLock::new();
    unsafe {
      ONCE_LOCK.get_or_init(|| {
        super::grpc_gcp_handshaker_proto::grpc__gcp__HandshakerStatus_msg_init.0 =
            ::protobuf::__internal::runtime::build_mini_table("$)P1X");
        ::protobuf::__internal::runtime::link_mini_table(
            super::grpc_gcp_handshaker_proto::grpc__gcp__HandshakerStatus_msg_init.0, &[], &[]);
        ::protobuf::__internal::runtime::MiniTableInitPtr(super::grpc_gcp_handshaker_proto::grpc__gcp__HandshakerStatus_msg_init.0)
      }).0
    }
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetArena for HandshakerStatus {
  fn get_arena(&mut self, _private: ::protobuf::__internal::Private) -> &::protobuf::__internal::runtime::Arena {
    self.inner.arena()
  }
}

unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtrMut for HandshakerStatus {
  type Msg = HandshakerStatus;
  fn get_ptr_mut(&mut self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<HandshakerStatus> {
    self.inner.ptr_mut()
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtr for HandshakerStatus {
  type Msg = HandshakerStatus;
  fn get_ptr(&self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<HandshakerStatus> {
    self.inner.ptr()
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtrMut for HandshakerStatusMut<'_> {
  type Msg = HandshakerStatus;
  fn get_ptr_mut(&mut self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<HandshakerStatus> {
    self.inner.ptr_mut()
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtr for HandshakerStatusMut<'_> {
  type Msg = HandshakerStatus;
  fn get_ptr(&self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<HandshakerStatus> {
    self.inner.ptr()
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtr for HandshakerStatusView<'_> {
  type Msg = HandshakerStatus;
  fn get_ptr(&self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<HandshakerStatus> {
    self.inner.ptr()
  }
}

unsafe impl ::protobuf::__internal::runtime::UpbGetArena for HandshakerStatusMut<'_> {
  fn get_arena(&mut self, _private: ::protobuf::__internal::Private) -> &::protobuf::__internal::runtime::Arena {
    self.inner.arena()
  }
}



// This variable must not be referenced except by protobuf generated
// code.
pub(crate) static mut grpc__gcp__HandshakerResp_msg_init: ::protobuf::__internal::runtime::MiniTableInitPtr =
    ::protobuf::__internal::runtime::MiniTableInitPtr(::protobuf::__internal::runtime::MiniTablePtr::dangling());
#[allow(non_camel_case_types)]
pub struct HandshakerResp {
  inner: ::protobuf::__internal::runtime::OwnedMessageInner<HandshakerResp>
}

impl ::protobuf::Message for HandshakerResp {
  type MessageView<'msg> = HandshakerRespView<'msg>;
  type MessageMut<'msg> = HandshakerRespMut<'msg>;
}

impl ::std::default::Default for HandshakerResp {
  fn default() -> Self {
    Self::new()
  }
}

impl ::std::fmt::Debug for HandshakerResp {
  fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
    write!(f, "{}", ::protobuf::__internal::runtime::debug_string(self))
  }
}

// SAFETY:
// - `HandshakerResp` is `Sync` because it does not implement interior mutability.
//    Neither does `HandshakerRespMut`.
unsafe impl ::std::marker::Sync for HandshakerResp {}

// SAFETY:
// - `HandshakerResp` is `Send` because it uniquely owns its arena and does
//   not use thread-local data.
unsafe impl ::std::marker::Send for HandshakerResp {}

impl ::protobuf::Proxied for HandshakerResp {
  type View<'msg> = HandshakerRespView<'msg>;
}

impl ::protobuf::__internal::SealedInternal for HandshakerResp {}

impl ::protobuf::MutProxied for HandshakerResp {
  type Mut<'msg> = HandshakerRespMut<'msg>;
}

#[derive(Copy, Clone)]
#[allow(dead_code)]
pub struct HandshakerRespView<'msg> {
  inner: ::protobuf::__internal::runtime::MessageViewInner<'msg, HandshakerResp>,
}

impl<'msg> ::protobuf::__internal::SealedInternal for HandshakerRespView<'msg> {}

impl<'msg> ::protobuf::MessageView<'msg> for HandshakerRespView<'msg> {
  type Message = HandshakerResp;
}

impl ::std::fmt::Debug for HandshakerRespView<'_> {
  fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
    write!(f, "{}", ::protobuf::__internal::runtime::debug_string(self))
  }
}

impl ::std::default::Default for HandshakerRespView<'_> {
  fn default() -> HandshakerRespView<'static> {
    ::protobuf::__internal::runtime::MessageViewInner::default().into()
  }
}

impl<'msg> From<::protobuf::__internal::runtime::MessageViewInner<'msg, HandshakerResp>> for HandshakerRespView<'msg> {
  fn from(inner: ::protobuf::__internal::runtime::MessageViewInner<'msg, HandshakerResp>) -> Self {
    Self { inner }
  }
}

#[allow(dead_code)]
impl<'msg> HandshakerRespView<'msg> {

  pub fn to_owned(&self) -> HandshakerResp {
    ::protobuf::IntoProxied::into_proxied(*self, ::protobuf::__internal::Private)
  }

  // out_frames: optional bytes
  pub fn out_frames(self) -> ::protobuf::View<'msg, ::protobuf::ProtoBytes> {
    let str_view = unsafe {
      self.inner.ptr().get_string_at_index(
        0, (b"").into()
      )
    };
    unsafe { str_view.as_ref() }
  }

  // bytes_consumed: optional uint32
  pub fn bytes_consumed(self) -> u32 {
    unsafe {
      // TODO: b/361751487: This .into() and .try_into() is only
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      // perfectly (and do an unchecked conversion for
      // i32->enum types, since even for closed enums we trust
      // upb to only return one of the named values).
      self.inner.ptr().get_u32_at_index(
        1, (0u32).into()
      ).try_into().unwrap()
    }
  }

  // result: optional message grpc.gcp.HandshakerResult
  pub fn has_result(self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(2)
    }
  }
  pub fn result_opt(self) -> ::std::option::Option<super::grpc_gcp_handshaker_proto::HandshakerResultView<'msg>> {
    self.has_result().then(|| self.result())
  }
  pub fn result(self) -> super::grpc_gcp_handshaker_proto::HandshakerResultView<'msg> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(2)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(super::grpc_gcp_handshaker_proto::HandshakerResultView::default())
  }

  // status: optional message grpc.gcp.HandshakerStatus
  pub fn has_status(self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(3)
    }
  }
  pub fn status_opt(self) -> ::std::option::Option<super::grpc_gcp_handshaker_proto::HandshakerStatusView<'msg>> {
    self.has_status().then(|| self.status())
  }
  pub fn status(self) -> super::grpc_gcp_handshaker_proto::HandshakerStatusView<'msg> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(3)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(super::grpc_gcp_handshaker_proto::HandshakerStatusView::default())
  }

}

// SAFETY:
// - `HandshakerRespView` is `Sync` because it does not support mutation.
unsafe impl ::std::marker::Sync for HandshakerRespView<'_> {}

// SAFETY:
// - `HandshakerRespView` is `Send` because while its alive a `HandshakerRespMut` cannot.
// - `HandshakerRespView` does not use thread-local data.
unsafe impl ::std::marker::Send for HandshakerRespView<'_> {}

impl<'msg> ::protobuf::AsView for HandshakerRespView<'msg> {
  type Proxied = HandshakerResp;
  fn as_view(&self) -> ::protobuf::View<'msg, HandshakerResp> {
    *self
  }
}

impl<'msg> ::protobuf::IntoView<'msg> for HandshakerRespView<'msg> {
  fn into_view<'shorter>(self) -> HandshakerRespView<'shorter>
  where
      'msg: 'shorter {
    self
  }
}

impl<'msg> ::protobuf::IntoProxied<HandshakerResp> for HandshakerRespView<'msg> {
  fn into_proxied(self, _private: ::protobuf::__internal::Private) -> HandshakerResp {
    let mut dst = HandshakerResp::new();
    assert!(unsafe {
      dst.inner.ptr_mut().deep_copy(self.inner.ptr(), dst.inner.arena())
    });
    dst
  }
}

impl<'msg> ::protobuf::IntoProxied<HandshakerResp> for HandshakerRespMut<'msg> {
  fn into_proxied(self, _private: ::protobuf::__internal::Private) -> HandshakerResp {
    ::protobuf::IntoProxied::into_proxied(::protobuf::IntoView::into_view(self), _private)
  }
}

impl ::protobuf::__internal::EntityType for HandshakerResp {
    type Tag = ::protobuf::__internal::entity_tag::MessageTag;
}

impl<'msg> ::protobuf::__internal::EntityType for HandshakerRespView<'msg> {
    type Tag = ::protobuf::__internal::entity_tag::ViewProxyTag;
}

impl<'msg> ::protobuf::__internal::EntityType for HandshakerRespMut<'msg> {
    type Tag = ::protobuf::__internal::entity_tag::MutProxyTag;
}

#[allow(dead_code)]
#[allow(non_camel_case_types)]
pub struct HandshakerRespMut<'msg> {
  inner: ::protobuf::__internal::runtime::MessageMutInner<'msg, HandshakerResp>,
}

impl<'msg> ::protobuf::__internal::SealedInternal for HandshakerRespMut<'msg> {}

impl<'msg> ::protobuf::MessageMut<'msg> for HandshakerRespMut<'msg> {
  type Message = HandshakerResp;
}

impl ::std::fmt::Debug for HandshakerRespMut<'_> {
  fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
    write!(f, "{}", ::protobuf::__internal::runtime::debug_string(self))
  }
}

impl<'msg> From<::protobuf::__internal::runtime::MessageMutInner<'msg, HandshakerResp>> for HandshakerRespMut<'msg> {
  fn from(inner: ::protobuf::__internal::runtime::MessageMutInner<'msg, HandshakerResp>) -> Self {
    Self { inner }
  }
}

#[allow(dead_code)]
impl<'msg> HandshakerRespMut<'msg> {

  #[doc(hidden)]
  pub fn as_message_mut_inner(&mut self, _private: ::protobuf::__internal::Private)
    -> ::protobuf::__internal::runtime::MessageMutInner<'msg, HandshakerResp> {
    self.inner.reborrow()
  }

  pub fn to_owned(&self) -> HandshakerResp {
    ::protobuf::AsView::as_view(self).to_owned()
  }

  // out_frames: optional bytes
  pub fn out_frames(&self) -> ::protobuf::View<'_, ::protobuf::ProtoBytes> {
    let str_view = unsafe {
      self.inner.ptr().get_string_at_index(
        0, (b"").into()
      )
    };
    unsafe { str_view.as_ref() }
  }
  pub fn set_out_frames(&mut self, val: impl ::protobuf::IntoProxied<::protobuf::ProtoBytes>) {
    unsafe {
      ::protobuf::__internal::runtime::message_set_bytes_field(
        ::protobuf::AsMut::as_mut(self).inner,
        0,
        val);
    }
  }

  // bytes_consumed: optional uint32
  pub fn bytes_consumed(&self) -> u32 {
    unsafe {
      // TODO: b/361751487: This .into() and .try_into() is only
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      // perfectly (and do an unchecked conversion for
      // i32->enum types, since even for closed enums we trust
      // upb to only return one of the named values).
      self.inner.ptr().get_u32_at_index(
        1, (0u32).into()
      ).try_into().unwrap()
    }
  }
  pub fn set_bytes_consumed(&mut self, val: u32) {
    unsafe {
      // TODO: b/361751487: This .into() is only here
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      //perfectly.
      self.inner.ptr_mut().set_base_field_u32_at_index(
        1, val.into()
      )
    }
  }

  // result: optional message grpc.gcp.HandshakerResult
  pub fn has_result(&self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(2)
    }
  }
  pub fn clear_result(&mut self) {
    unsafe {
      self.inner.ptr().clear_field_at_index(
        2
      );
    }
  }
  pub fn result_opt(&self) -> ::std::option::Option<super::grpc_gcp_handshaker_proto::HandshakerResultView<'_>> {
    self.has_result().then(|| self.result())
  }
  pub fn result(&self) -> super::grpc_gcp_handshaker_proto::HandshakerResultView<'_> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(2)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(super::grpc_gcp_handshaker_proto::HandshakerResultView::default())
  }
  pub fn result_mut(&mut self) -> super::grpc_gcp_handshaker_proto::HandshakerResultMut<'_> {
     let ptr = unsafe {
       self.inner.ptr_mut().get_or_create_mutable_message_at_index(
         2, self.inner.arena()
       ).unwrap()
     };
     ::protobuf::__internal::runtime::MessageMutInner::from_parent(
         self.as_message_mut_inner(::protobuf::__internal::Private),
         ptr
     ).into()
  }
  pub fn set_result(&mut self,
    val: impl ::protobuf::IntoProxied<super::grpc_gcp_handshaker_proto::HandshakerResult>) {

    unsafe {
      ::protobuf::__internal::runtime::message_set_sub_message(
        ::protobuf::AsMut::as_mut(self).inner,
        2,
        val
      );
    }
  }

  // status: optional message grpc.gcp.HandshakerStatus
  pub fn has_status(&self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(3)
    }
  }
  pub fn clear_status(&mut self) {
    unsafe {
      self.inner.ptr().clear_field_at_index(
        3
      );
    }
  }
  pub fn status_opt(&self) -> ::std::option::Option<super::grpc_gcp_handshaker_proto::HandshakerStatusView<'_>> {
    self.has_status().then(|| self.status())
  }
  pub fn status(&self) -> super::grpc_gcp_handshaker_proto::HandshakerStatusView<'_> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(3)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(super::grpc_gcp_handshaker_proto::HandshakerStatusView::default())
  }
  pub fn status_mut(&mut self) -> super::grpc_gcp_handshaker_proto::HandshakerStatusMut<'_> {
     let ptr = unsafe {
       self.inner.ptr_mut().get_or_create_mutable_message_at_index(
         3, self.inner.arena()
       ).unwrap()
     };
     ::protobuf::__internal::runtime::MessageMutInner::from_parent(
         self.as_message_mut_inner(::protobuf::__internal::Private),
         ptr
     ).into()
  }
  pub fn set_status(&mut self,
    val: impl ::protobuf::IntoProxied<super::grpc_gcp_handshaker_proto::HandshakerStatus>) {

    unsafe {
      ::protobuf::__internal::runtime::message_set_sub_message(
        ::protobuf::AsMut::as_mut(self).inner,
        3,
        val
      );
    }
  }

}

// SAFETY:
// - `HandshakerRespMut` does not perform any shared mutation.
unsafe impl ::std::marker::Send for HandshakerRespMut<'_> {}

// SAFETY:
// - `HandshakerRespMut` does not perform any shared mutation.
unsafe impl ::std::marker::Sync for HandshakerRespMut<'_> {}

impl<'msg> ::protobuf::AsView for HandshakerRespMut<'msg> {
  type Proxied = HandshakerResp;
  fn as_view(&self) -> ::protobuf::View<'_, HandshakerResp> {
    self.inner.as_view().into()
  }
}

impl<'msg> ::protobuf::IntoView<'msg> for HandshakerRespMut<'msg> {
  fn into_view<'shorter>(self) -> ::protobuf::View<'shorter, HandshakerResp>
  where
      'msg: 'shorter {
    self.inner.as_view().into()
  }
}

impl<'msg> ::protobuf::AsMut for HandshakerRespMut<'msg> {
  type MutProxied = HandshakerResp;
  fn as_mut(&mut self) -> HandshakerRespMut<'msg> {
    self.inner.reborrow().into()
  }
}

impl<'msg> ::protobuf::IntoMut<'msg> for HandshakerRespMut<'msg> {
  fn into_mut<'shorter>(self) -> HandshakerRespMut<'shorter>
  where
      'msg: 'shorter {
    self
  }
}

#[allow(dead_code)]
impl HandshakerResp {
  pub fn new() -> Self {
    Self { inner: ::protobuf::__internal::runtime::OwnedMessageInner::<Self>::new() }
  }


  #[doc(hidden)]
  pub fn as_message_mut_inner(&mut self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessageMutInner<'_, HandshakerResp> {
    ::protobuf::__internal::runtime::MessageMutInner::mut_of_owned(&mut self.inner)
  }

  pub fn as_view(&self) -> HandshakerRespView<'_> {
    ::protobuf::__internal::runtime::MessageViewInner::view_of_owned(&self.inner).into()
  }

  pub fn as_mut(&mut self) -> HandshakerRespMut<'_> {
    ::protobuf::__internal::runtime::MessageMutInner::mut_of_owned(&mut self.inner).into()
  }

  // out_frames: optional bytes
  pub fn out_frames(&self) -> ::protobuf::View<'_, ::protobuf::ProtoBytes> {
    let str_view = unsafe {
      self.inner.ptr().get_string_at_index(
        0, (b"").into()
      )
    };
    unsafe { str_view.as_ref() }
  }
  pub fn set_out_frames(&mut self, val: impl ::protobuf::IntoProxied<::protobuf::ProtoBytes>) {
    unsafe {
      ::protobuf::__internal::runtime::message_set_bytes_field(
        ::protobuf::AsMut::as_mut(self).inner,
        0,
        val);
    }
  }

  // bytes_consumed: optional uint32
  pub fn bytes_consumed(&self) -> u32 {
    unsafe {
      // TODO: b/361751487: This .into() and .try_into() is only
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      // perfectly (and do an unchecked conversion for
      // i32->enum types, since even for closed enums we trust
      // upb to only return one of the named values).
      self.inner.ptr().get_u32_at_index(
        1, (0u32).into()
      ).try_into().unwrap()
    }
  }
  pub fn set_bytes_consumed(&mut self, val: u32) {
    unsafe {
      // TODO: b/361751487: This .into() is only here
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      //perfectly.
      self.inner.ptr_mut().set_base_field_u32_at_index(
        1, val.into()
      )
    }
  }

  // result: optional message grpc.gcp.HandshakerResult
  pub fn has_result(&self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(2)
    }
  }
  pub fn clear_result(&mut self) {
    unsafe {
      self.inner.ptr().clear_field_at_index(
        2
      );
    }
  }
  pub fn result_opt(&self) -> ::std::option::Option<super::grpc_gcp_handshaker_proto::HandshakerResultView<'_>> {
    self.has_result().then(|| self.result())
  }
  pub fn result(&self) -> super::grpc_gcp_handshaker_proto::HandshakerResultView<'_> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(2)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(super::grpc_gcp_handshaker_proto::HandshakerResultView::default())
  }
  pub fn result_mut(&mut self) -> super::grpc_gcp_handshaker_proto::HandshakerResultMut<'_> {
     let ptr = unsafe {
       self.inner.ptr_mut().get_or_create_mutable_message_at_index(
         2, self.inner.arena()
       ).unwrap()
     };
     ::protobuf::__internal::runtime::MessageMutInner::from_parent(
         self.as_message_mut_inner(::protobuf::__internal::Private),
         ptr
     ).into()
  }
  pub fn set_result(&mut self,
    val: impl ::protobuf::IntoProxied<super::grpc_gcp_handshaker_proto::HandshakerResult>) {

    unsafe {
      ::protobuf::__internal::runtime::message_set_sub_message(
        ::protobuf::AsMut::as_mut(self).inner,
        2,
        val
      );
    }
  }

  // status: optional message grpc.gcp.HandshakerStatus
  pub fn has_status(&self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(3)
    }
  }
  pub fn clear_status(&mut self) {
    unsafe {
      self.inner.ptr().clear_field_at_index(
        3
      );
    }
  }
  pub fn status_opt(&self) -> ::std::option::Option<super::grpc_gcp_handshaker_proto::HandshakerStatusView<'_>> {
    self.has_status().then(|| self.status())
  }
  pub fn status(&self) -> super::grpc_gcp_handshaker_proto::HandshakerStatusView<'_> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(3)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(super::grpc_gcp_handshaker_proto::HandshakerStatusView::default())
  }
  pub fn status_mut(&mut self) -> super::grpc_gcp_handshaker_proto::HandshakerStatusMut<'_> {
     let ptr = unsafe {
       self.inner.ptr_mut().get_or_create_mutable_message_at_index(
         3, self.inner.arena()
       ).unwrap()
     };
     ::protobuf::__internal::runtime::MessageMutInner::from_parent(
         self.as_message_mut_inner(::protobuf::__internal::Private),
         ptr
     ).into()
  }
  pub fn set_status(&mut self,
    val: impl ::protobuf::IntoProxied<super::grpc_gcp_handshaker_proto::HandshakerStatus>) {

    unsafe {
      ::protobuf::__internal::runtime::message_set_sub_message(
        ::protobuf::AsMut::as_mut(self).inner,
        3,
        val
      );
    }
  }

}  // impl HandshakerResp

impl ::std::ops::Drop for HandshakerResp {
  #[inline]
  fn drop(&mut self) {
  }
}

impl ::std::clone::Clone for HandshakerResp {
  fn clone(&self) -> Self {
    self.as_view().to_owned()
  }
}

impl ::protobuf::AsView for HandshakerResp {
  type Proxied = Self;
  fn as_view(&self) -> HandshakerRespView<'_> {
    self.as_view()
  }
}

impl ::protobuf::AsMut for HandshakerResp {
  type MutProxied = Self;
  fn as_mut(&mut self) -> HandshakerRespMut<'_> {
    self.as_mut()
  }
}

unsafe impl ::protobuf::__internal::runtime::AssociatedMiniTable for HandshakerResp {
  fn mini_table() -> ::protobuf::__internal::runtime::MiniTablePtr {
    static ONCE_LOCK: ::std::sync::OnceLock<::protobuf::__internal::runtime::MiniTableInitPtr> =
        ::std::sync::OnceLock::new();
    unsafe {
      ONCE_LOCK.get_or_init(|| {
        super::grpc_gcp_handshaker_proto::grpc__gcp__HandshakerResp_msg_init.0 =
            ::protobuf::__internal::runtime::build_mini_table("$0P)P33");
        ::protobuf::__internal::runtime::link_mini_table(
            super::grpc_gcp_handshaker_proto::grpc__gcp__HandshakerResp_msg_init.0, &[<super::grpc_gcp_handshaker_proto::HandshakerResult as ::protobuf::__internal::runtime::AssociatedMiniTable>::mini_table(),
            <super::grpc_gcp_handshaker_proto::HandshakerStatus as ::protobuf::__internal::runtime::AssociatedMiniTable>::mini_table(),
            ], &[]);
        ::protobuf::__internal::runtime::MiniTableInitPtr(super::grpc_gcp_handshaker_proto::grpc__gcp__HandshakerResp_msg_init.0)
      }).0
    }
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetArena for HandshakerResp {
  fn get_arena(&mut self, _private: ::protobuf::__internal::Private) -> &::protobuf::__internal::runtime::Arena {
    self.inner.arena()
  }
}

unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtrMut for HandshakerResp {
  type Msg = HandshakerResp;
  fn get_ptr_mut(&mut self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<HandshakerResp> {
    self.inner.ptr_mut()
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtr for HandshakerResp {
  type Msg = HandshakerResp;
  fn get_ptr(&self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<HandshakerResp> {
    self.inner.ptr()
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtrMut for HandshakerRespMut<'_> {
  type Msg = HandshakerResp;
  fn get_ptr_mut(&mut self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<HandshakerResp> {
    self.inner.ptr_mut()
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtr for HandshakerRespMut<'_> {
  type Msg = HandshakerResp;
  fn get_ptr(&self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<HandshakerResp> {
    self.inner.ptr()
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtr for HandshakerRespView<'_> {
  type Msg = HandshakerResp;
  fn get_ptr(&self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<HandshakerResp> {
    self.inner.ptr()
  }
}

unsafe impl ::protobuf::__internal::runtime::UpbGetArena for HandshakerRespMut<'_> {
  fn get_arena(&mut self, _private: ::protobuf::__internal::Private) -> &::protobuf::__internal::runtime::Arena {
    self.inner.arena()
  }
}



#[repr(transparent)]
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct HandshakeProtocol(i32);

#[allow(non_upper_case_globals)]
impl HandshakeProtocol {
  pub const Unspecified: HandshakeProtocol = HandshakeProtocol(0);
  pub const Tls: HandshakeProtocol = HandshakeProtocol(1);
  pub const Alts: HandshakeProtocol = HandshakeProtocol(2);

  fn constant_name(&self) -> ::std::option::Option<&'static str> {
    #[allow(unreachable_patterns)] // In the case of aliases, just emit them all and let the first one match.
    Some(match self.0 {
      0 => "Unspecified",
      1 => "Tls",
      2 => "Alts",
      _ => return None
    })
  }
}

impl ::std::convert::From<HandshakeProtocol> for i32 {
  fn from(val: HandshakeProtocol) -> i32 {
    val.0
  }
}

impl ::std::convert::From<i32> for HandshakeProtocol {
  fn from(val: i32) -> HandshakeProtocol {
    Self(val)
  }
}

impl ::std::default::Default for HandshakeProtocol {
  fn default() -> Self {
    Self(0)
  }
}

impl ::std::fmt::Debug for HandshakeProtocol {
  fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
    if let Some(constant_name) = self.constant_name() {
      write!(f, "HandshakeProtocol::{}", constant_name)
    } else {
      write!(f, "HandshakeProtocol::from({})", self.0)
    }
  }
}

impl ::protobuf::IntoProxied<i32> for HandshakeProtocol {
  fn into_proxied(self, _: ::protobuf::__internal::Private) -> i32 {
    self.0
  }
}

impl ::protobuf::__internal::SealedInternal for HandshakeProtocol {}

impl ::protobuf::Proxied for HandshakeProtocol {
  type View<'a> = HandshakeProtocol;
}

impl ::protobuf::AsView for HandshakeProtocol {
  type Proxied = HandshakeProtocol;

  fn as_view(&self) -> HandshakeProtocol {
    *self
  }
}

impl<'msg> ::protobuf::IntoView<'msg> for HandshakeProtocol {
  fn into_view<'shorter>(self) -> HandshakeProtocol where 'msg: 'shorter {
    self
  }
}

// SAFETY: this is an enum type
unsafe impl ::protobuf::__internal::Enum for HandshakeProtocol {
  const NAME: &'static str = "HandshakeProtocol";

  fn is_known(value: i32) -> bool {
    matches!(value, 0|1|2)
  }
}

impl ::protobuf::__internal::EntityType for HandshakeProtocol {
    type Tag = ::protobuf::__internal::entity_tag::EnumTag;
}


#[repr(transparent)]
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NetworkProtocol(i32);

#[allow(non_upper_case_globals)]
impl NetworkProtocol {
  pub const Unspecified: NetworkProtocol = NetworkProtocol(0);
  pub const Tcp: NetworkProtocol = NetworkProtocol(1);
  pub const Udp: NetworkProtocol = NetworkProtocol(2);

  fn constant_name(&self) -> ::std::option::Option<&'static str> {
    #[allow(unreachable_patterns)] // In the case of aliases, just emit them all and let the first one match.
    Some(match self.0 {
      0 => "Unspecified",
      1 => "Tcp",
      2 => "Udp",
      _ => return None
    })
  }
}

impl ::std::convert::From<NetworkProtocol> for i32 {
  fn from(val: NetworkProtocol) -> i32 {
    val.0
  }
}

impl ::std::convert::From<i32> for NetworkProtocol {
  fn from(val: i32) -> NetworkProtocol {
    Self(val)
  }
}

impl ::std::default::Default for NetworkProtocol {
  fn default() -> Self {
    Self(0)
  }
}

impl ::std::fmt::Debug for NetworkProtocol {
  fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
    if let Some(constant_name) = self.constant_name() {
      write!(f, "NetworkProtocol::{}", constant_name)
    } else {
      write!(f, "NetworkProtocol::from({})", self.0)
    }
  }
}

impl ::protobuf::IntoProxied<i32> for NetworkProtocol {
  fn into_proxied(self, _: ::protobuf::__internal::Private) -> i32 {
    self.0
  }
}

impl ::protobuf::__internal::SealedInternal for NetworkProtocol {}

impl ::protobuf::Proxied for NetworkProtocol {
  type View<'a> = NetworkProtocol;
}

impl ::protobuf::AsView for NetworkProtocol {
  type Proxied = NetworkProtocol;

  fn as_view(&self) -> NetworkProtocol {
    *self
  }
}

impl<'msg> ::protobuf::IntoView<'msg> for NetworkProtocol {
  fn into_view<'shorter>(self) -> NetworkProtocol where 'msg: 'shorter {
    self
  }
}

// SAFETY: this is an enum type
unsafe impl ::protobuf::__internal::Enum for NetworkProtocol {
  const NAME: &'static str = "NetworkProtocol";

  fn is_known(value: i32) -> bool {
    matches!(value, 0|1|2)
  }
}

impl ::protobuf::__internal::EntityType for NetworkProtocol {
    type Tag = ::protobuf::__internal::entity_tag::EnumTag;
}


