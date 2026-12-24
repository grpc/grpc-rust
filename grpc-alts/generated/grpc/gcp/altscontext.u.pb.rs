const _: () = ::protobuf::__internal::assert_compatible_gencode_version("0.36.2-release");
// This variable must not be referenced except by protobuf generated
// code.
pub(crate) static mut grpc__gcp__AltsContext_msg_init: ::protobuf::__internal::runtime::MiniTableInitPtr =
    ::protobuf::__internal::runtime::MiniTableInitPtr(::protobuf::__internal::runtime::MiniTablePtr::dangling());
#[allow(non_camel_case_types)]
pub struct AltsContext {
  inner: ::protobuf::__internal::runtime::OwnedMessageInner<AltsContext>
}

impl ::protobuf::Message for AltsContext {
  type MessageView<'msg> = AltsContextView<'msg>;
  type MessageMut<'msg> = AltsContextMut<'msg>;
}

impl ::std::default::Default for AltsContext {
  fn default() -> Self {
    Self::new()
  }
}

impl ::std::fmt::Debug for AltsContext {
  fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
    write!(f, "{}", ::protobuf::__internal::runtime::debug_string(self))
  }
}

// SAFETY:
// - `AltsContext` is `Sync` because it does not implement interior mutability.
//    Neither does `AltsContextMut`.
unsafe impl ::std::marker::Sync for AltsContext {}

// SAFETY:
// - `AltsContext` is `Send` because it uniquely owns its arena and does
//   not use thread-local data.
unsafe impl ::std::marker::Send for AltsContext {}

impl ::protobuf::Proxied for AltsContext {
  type View<'msg> = AltsContextView<'msg>;
}

impl ::protobuf::__internal::SealedInternal for AltsContext {}

impl ::protobuf::MutProxied for AltsContext {
  type Mut<'msg> = AltsContextMut<'msg>;
}

#[derive(Copy, Clone)]
#[allow(dead_code)]
pub struct AltsContextView<'msg> {
  inner: ::protobuf::__internal::runtime::MessageViewInner<'msg, AltsContext>,
}

impl<'msg> ::protobuf::__internal::SealedInternal for AltsContextView<'msg> {}

impl<'msg> ::protobuf::MessageView<'msg> for AltsContextView<'msg> {
  type Message = AltsContext;
}

impl ::std::fmt::Debug for AltsContextView<'_> {
  fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
    write!(f, "{}", ::protobuf::__internal::runtime::debug_string(self))
  }
}

impl ::std::default::Default for AltsContextView<'_> {
  fn default() -> AltsContextView<'static> {
    ::protobuf::__internal::runtime::MessageViewInner::default().into()
  }
}

impl<'msg> From<::protobuf::__internal::runtime::MessageViewInner<'msg, AltsContext>> for AltsContextView<'msg> {
  fn from(inner: ::protobuf::__internal::runtime::MessageViewInner<'msg, AltsContext>) -> Self {
    Self { inner }
  }
}

#[allow(dead_code)]
impl<'msg> AltsContextView<'msg> {

  pub fn to_owned(&self) -> AltsContext {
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

  // security_level: optional enum grpc.gcp.SecurityLevel
  pub fn security_level(self) -> super::grpc_gcp_transport_security_common_proto::SecurityLevel {
    unsafe {
      // TODO: b/361751487: This .into() and .try_into() is only
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      // perfectly (and do an unchecked conversion for
      // i32->enum types, since even for closed enums we trust
      // upb to only return one of the named values).
      self.inner.ptr().get_i32_at_index(
        2, (super::grpc_gcp_transport_security_common_proto::SecurityLevel::SecurityNone).into()
      ).try_into().unwrap()
    }
  }

  // peer_service_account: optional string
  pub fn peer_service_account(self) -> ::protobuf::View<'msg, ::protobuf::ProtoString> {
    let str_view = unsafe {
      self.inner.ptr().get_string_at_index(
        3, (b"").into()
      )
    };
    ::protobuf::ProtoStr::from_utf8_unchecked(unsafe { str_view.as_ref() })
  }

  // local_service_account: optional string
  pub fn local_service_account(self) -> ::protobuf::View<'msg, ::protobuf::ProtoString> {
    let str_view = unsafe {
      self.inner.ptr().get_string_at_index(
        4, (b"").into()
      )
    };
    ::protobuf::ProtoStr::from_utf8_unchecked(unsafe { str_view.as_ref() })
  }

  // peer_rpc_versions: optional message grpc.gcp.RpcProtocolVersions
  pub fn has_peer_rpc_versions(self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(5)
    }
  }
  pub fn peer_rpc_versions_opt(self) -> ::std::option::Option<super::grpc_gcp_transport_security_common_proto::RpcProtocolVersionsView<'msg>> {
    self.has_peer_rpc_versions().then(|| self.peer_rpc_versions())
  }
  pub fn peer_rpc_versions(self) -> super::grpc_gcp_transport_security_common_proto::RpcProtocolVersionsView<'msg> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(5)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(super::grpc_gcp_transport_security_common_proto::RpcProtocolVersionsView::default())
  }

  // peer_attributes: repeated message grpc.gcp.AltsContext.PeerAttributesEntry
  pub fn peer_attributes(self)
    -> ::protobuf::MapView<'msg, ::protobuf::ProtoString, ::protobuf::ProtoString> {
    unsafe {
      <Self as ::protobuf::__internal::runtime::UpbGetMessagePtr>::get_ptr(&self, ::protobuf::__internal::Private)
        .get_map_at_index(6)
        .map_or_else(
          ::protobuf::__internal::runtime::empty_map::<::protobuf::ProtoString, ::protobuf::ProtoString>,
          |raw| ::protobuf::MapView::from_raw(::protobuf::__internal::Private, raw)
        )
    }
  }

}

// SAFETY:
// - `AltsContextView` is `Sync` because it does not support mutation.
unsafe impl ::std::marker::Sync for AltsContextView<'_> {}

// SAFETY:
// - `AltsContextView` is `Send` because while its alive a `AltsContextMut` cannot.
// - `AltsContextView` does not use thread-local data.
unsafe impl ::std::marker::Send for AltsContextView<'_> {}

impl<'msg> ::protobuf::AsView for AltsContextView<'msg> {
  type Proxied = AltsContext;
  fn as_view(&self) -> ::protobuf::View<'msg, AltsContext> {
    *self
  }
}

impl<'msg> ::protobuf::IntoView<'msg> for AltsContextView<'msg> {
  fn into_view<'shorter>(self) -> AltsContextView<'shorter>
  where
      'msg: 'shorter {
    self
  }
}

impl<'msg> ::protobuf::IntoProxied<AltsContext> for AltsContextView<'msg> {
  fn into_proxied(self, _private: ::protobuf::__internal::Private) -> AltsContext {
    let mut dst = AltsContext::new();
    assert!(unsafe {
      dst.inner.ptr_mut().deep_copy(self.inner.ptr(), dst.inner.arena())
    });
    dst
  }
}

impl<'msg> ::protobuf::IntoProxied<AltsContext> for AltsContextMut<'msg> {
  fn into_proxied(self, _private: ::protobuf::__internal::Private) -> AltsContext {
    ::protobuf::IntoProxied::into_proxied(::protobuf::IntoView::into_view(self), _private)
  }
}

impl ::protobuf::__internal::EntityType for AltsContext {
    type Tag = ::protobuf::__internal::entity_tag::MessageTag;
}

impl<'msg> ::protobuf::__internal::EntityType for AltsContextView<'msg> {
    type Tag = ::protobuf::__internal::entity_tag::ViewProxyTag;
}

impl<'msg> ::protobuf::__internal::EntityType for AltsContextMut<'msg> {
    type Tag = ::protobuf::__internal::entity_tag::MutProxyTag;
}

#[allow(dead_code)]
#[allow(non_camel_case_types)]
pub struct AltsContextMut<'msg> {
  inner: ::protobuf::__internal::runtime::MessageMutInner<'msg, AltsContext>,
}

impl<'msg> ::protobuf::__internal::SealedInternal for AltsContextMut<'msg> {}

impl<'msg> ::protobuf::MessageMut<'msg> for AltsContextMut<'msg> {
  type Message = AltsContext;
}

impl ::std::fmt::Debug for AltsContextMut<'_> {
  fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
    write!(f, "{}", ::protobuf::__internal::runtime::debug_string(self))
  }
}

impl<'msg> From<::protobuf::__internal::runtime::MessageMutInner<'msg, AltsContext>> for AltsContextMut<'msg> {
  fn from(inner: ::protobuf::__internal::runtime::MessageMutInner<'msg, AltsContext>) -> Self {
    Self { inner }
  }
}

#[allow(dead_code)]
impl<'msg> AltsContextMut<'msg> {

  #[doc(hidden)]
  pub fn as_message_mut_inner(&mut self, _private: ::protobuf::__internal::Private)
    -> ::protobuf::__internal::runtime::MessageMutInner<'msg, AltsContext> {
    self.inner.reborrow()
  }

  pub fn to_owned(&self) -> AltsContext {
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

  // security_level: optional enum grpc.gcp.SecurityLevel
  pub fn security_level(&self) -> super::grpc_gcp_transport_security_common_proto::SecurityLevel {
    unsafe {
      // TODO: b/361751487: This .into() and .try_into() is only
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      // perfectly (and do an unchecked conversion for
      // i32->enum types, since even for closed enums we trust
      // upb to only return one of the named values).
      self.inner.ptr().get_i32_at_index(
        2, (super::grpc_gcp_transport_security_common_proto::SecurityLevel::SecurityNone).into()
      ).try_into().unwrap()
    }
  }
  pub fn set_security_level(&mut self, val: super::grpc_gcp_transport_security_common_proto::SecurityLevel) {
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

  // peer_service_account: optional string
  pub fn peer_service_account(&self) -> ::protobuf::View<'_, ::protobuf::ProtoString> {
    let str_view = unsafe {
      self.inner.ptr().get_string_at_index(
        3, (b"").into()
      )
    };
    ::protobuf::ProtoStr::from_utf8_unchecked(unsafe { str_view.as_ref() })
  }
  pub fn set_peer_service_account(&mut self, val: impl ::protobuf::IntoProxied<::protobuf::ProtoString>) {
    unsafe {
      ::protobuf::__internal::runtime::message_set_string_field(
        ::protobuf::AsMut::as_mut(self).inner,
        3,
        val);
    }
  }

  // local_service_account: optional string
  pub fn local_service_account(&self) -> ::protobuf::View<'_, ::protobuf::ProtoString> {
    let str_view = unsafe {
      self.inner.ptr().get_string_at_index(
        4, (b"").into()
      )
    };
    ::protobuf::ProtoStr::from_utf8_unchecked(unsafe { str_view.as_ref() })
  }
  pub fn set_local_service_account(&mut self, val: impl ::protobuf::IntoProxied<::protobuf::ProtoString>) {
    unsafe {
      ::protobuf::__internal::runtime::message_set_string_field(
        ::protobuf::AsMut::as_mut(self).inner,
        4,
        val);
    }
  }

  // peer_rpc_versions: optional message grpc.gcp.RpcProtocolVersions
  pub fn has_peer_rpc_versions(&self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(5)
    }
  }
  pub fn clear_peer_rpc_versions(&mut self) {
    unsafe {
      self.inner.ptr().clear_field_at_index(
        5
      );
    }
  }
  pub fn peer_rpc_versions_opt(&self) -> ::std::option::Option<super::grpc_gcp_transport_security_common_proto::RpcProtocolVersionsView<'_>> {
    self.has_peer_rpc_versions().then(|| self.peer_rpc_versions())
  }
  pub fn peer_rpc_versions(&self) -> super::grpc_gcp_transport_security_common_proto::RpcProtocolVersionsView<'_> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(5)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(super::grpc_gcp_transport_security_common_proto::RpcProtocolVersionsView::default())
  }
  pub fn peer_rpc_versions_mut(&mut self) -> super::grpc_gcp_transport_security_common_proto::RpcProtocolVersionsMut<'_> {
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
  pub fn set_peer_rpc_versions(&mut self,
    val: impl ::protobuf::IntoProxied<super::grpc_gcp_transport_security_common_proto::RpcProtocolVersions>) {

    unsafe {
      ::protobuf::__internal::runtime::message_set_sub_message(
        ::protobuf::AsMut::as_mut(self).inner,
        5,
        val
      );
    }
  }

  // peer_attributes: repeated message grpc.gcp.AltsContext.PeerAttributesEntry
  pub fn peer_attributes(&self)
    -> ::protobuf::MapView<'_, ::protobuf::ProtoString, ::protobuf::ProtoString> {
    unsafe {
      <Self as ::protobuf::__internal::runtime::UpbGetMessagePtr>::get_ptr(&self, ::protobuf::__internal::Private)
        .get_map_at_index(6)
        .map_or_else(
          ::protobuf::__internal::runtime::empty_map::<::protobuf::ProtoString, ::protobuf::ProtoString>,
          |raw| ::protobuf::MapView::from_raw(::protobuf::__internal::Private, raw)
        )
    }
  }
  pub fn peer_attributes_mut(&mut self)
    -> ::protobuf::MapMut<'_, ::protobuf::ProtoString, ::protobuf::ProtoString> {
    unsafe {
      let raw_map = <Self as ::protobuf::__internal::runtime::UpbGetMessagePtrMut>::get_ptr_mut(self, ::protobuf::__internal::Private)
        .get_or_create_mutable_map_at_index(
          6, self.inner.arena()).unwrap();
      let inner = ::protobuf::__internal::runtime::InnerMapMut::new(
        raw_map, self.inner.arena());
      ::protobuf::MapMut::from_inner(::protobuf::__internal::Private, inner)
    }
  }
  pub fn set_peer_attributes(
      &mut self,
      src: impl ::protobuf::IntoProxied<::protobuf::Map<::protobuf::ProtoString, ::protobuf::ProtoString>>) {
    unsafe {
      ::protobuf::__internal::runtime::message_set_map_field(
        ::protobuf::AsMut::as_mut(self).inner,
        6,
        src);
    }
  }

}

// SAFETY:
// - `AltsContextMut` does not perform any shared mutation.
unsafe impl ::std::marker::Send for AltsContextMut<'_> {}

// SAFETY:
// - `AltsContextMut` does not perform any shared mutation.
unsafe impl ::std::marker::Sync for AltsContextMut<'_> {}

impl<'msg> ::protobuf::AsView for AltsContextMut<'msg> {
  type Proxied = AltsContext;
  fn as_view(&self) -> ::protobuf::View<'_, AltsContext> {
    self.inner.as_view().into()
  }
}

impl<'msg> ::protobuf::IntoView<'msg> for AltsContextMut<'msg> {
  fn into_view<'shorter>(self) -> ::protobuf::View<'shorter, AltsContext>
  where
      'msg: 'shorter {
    self.inner.as_view().into()
  }
}

impl<'msg> ::protobuf::AsMut for AltsContextMut<'msg> {
  type MutProxied = AltsContext;
  fn as_mut(&mut self) -> AltsContextMut<'msg> {
    self.inner.reborrow().into()
  }
}

impl<'msg> ::protobuf::IntoMut<'msg> for AltsContextMut<'msg> {
  fn into_mut<'shorter>(self) -> AltsContextMut<'shorter>
  where
      'msg: 'shorter {
    self
  }
}

#[allow(dead_code)]
impl AltsContext {
  pub fn new() -> Self {
    Self { inner: ::protobuf::__internal::runtime::OwnedMessageInner::<Self>::new() }
  }


  #[doc(hidden)]
  pub fn as_message_mut_inner(&mut self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessageMutInner<'_, AltsContext> {
    ::protobuf::__internal::runtime::MessageMutInner::mut_of_owned(&mut self.inner)
  }

  pub fn as_view(&self) -> AltsContextView<'_> {
    ::protobuf::__internal::runtime::MessageViewInner::view_of_owned(&self.inner).into()
  }

  pub fn as_mut(&mut self) -> AltsContextMut<'_> {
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

  // security_level: optional enum grpc.gcp.SecurityLevel
  pub fn security_level(&self) -> super::grpc_gcp_transport_security_common_proto::SecurityLevel {
    unsafe {
      // TODO: b/361751487: This .into() and .try_into() is only
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      // perfectly (and do an unchecked conversion for
      // i32->enum types, since even for closed enums we trust
      // upb to only return one of the named values).
      self.inner.ptr().get_i32_at_index(
        2, (super::grpc_gcp_transport_security_common_proto::SecurityLevel::SecurityNone).into()
      ).try_into().unwrap()
    }
  }
  pub fn set_security_level(&mut self, val: super::grpc_gcp_transport_security_common_proto::SecurityLevel) {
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

  // peer_service_account: optional string
  pub fn peer_service_account(&self) -> ::protobuf::View<'_, ::protobuf::ProtoString> {
    let str_view = unsafe {
      self.inner.ptr().get_string_at_index(
        3, (b"").into()
      )
    };
    ::protobuf::ProtoStr::from_utf8_unchecked(unsafe { str_view.as_ref() })
  }
  pub fn set_peer_service_account(&mut self, val: impl ::protobuf::IntoProxied<::protobuf::ProtoString>) {
    unsafe {
      ::protobuf::__internal::runtime::message_set_string_field(
        ::protobuf::AsMut::as_mut(self).inner,
        3,
        val);
    }
  }

  // local_service_account: optional string
  pub fn local_service_account(&self) -> ::protobuf::View<'_, ::protobuf::ProtoString> {
    let str_view = unsafe {
      self.inner.ptr().get_string_at_index(
        4, (b"").into()
      )
    };
    ::protobuf::ProtoStr::from_utf8_unchecked(unsafe { str_view.as_ref() })
  }
  pub fn set_local_service_account(&mut self, val: impl ::protobuf::IntoProxied<::protobuf::ProtoString>) {
    unsafe {
      ::protobuf::__internal::runtime::message_set_string_field(
        ::protobuf::AsMut::as_mut(self).inner,
        4,
        val);
    }
  }

  // peer_rpc_versions: optional message grpc.gcp.RpcProtocolVersions
  pub fn has_peer_rpc_versions(&self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(5)
    }
  }
  pub fn clear_peer_rpc_versions(&mut self) {
    unsafe {
      self.inner.ptr().clear_field_at_index(
        5
      );
    }
  }
  pub fn peer_rpc_versions_opt(&self) -> ::std::option::Option<super::grpc_gcp_transport_security_common_proto::RpcProtocolVersionsView<'_>> {
    self.has_peer_rpc_versions().then(|| self.peer_rpc_versions())
  }
  pub fn peer_rpc_versions(&self) -> super::grpc_gcp_transport_security_common_proto::RpcProtocolVersionsView<'_> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(5)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(super::grpc_gcp_transport_security_common_proto::RpcProtocolVersionsView::default())
  }
  pub fn peer_rpc_versions_mut(&mut self) -> super::grpc_gcp_transport_security_common_proto::RpcProtocolVersionsMut<'_> {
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
  pub fn set_peer_rpc_versions(&mut self,
    val: impl ::protobuf::IntoProxied<super::grpc_gcp_transport_security_common_proto::RpcProtocolVersions>) {

    unsafe {
      ::protobuf::__internal::runtime::message_set_sub_message(
        ::protobuf::AsMut::as_mut(self).inner,
        5,
        val
      );
    }
  }

  // peer_attributes: repeated message grpc.gcp.AltsContext.PeerAttributesEntry
  pub fn peer_attributes(&self)
    -> ::protobuf::MapView<'_, ::protobuf::ProtoString, ::protobuf::ProtoString> {
    unsafe {
      <Self as ::protobuf::__internal::runtime::UpbGetMessagePtr>::get_ptr(&self, ::protobuf::__internal::Private)
        .get_map_at_index(6)
        .map_or_else(
          ::protobuf::__internal::runtime::empty_map::<::protobuf::ProtoString, ::protobuf::ProtoString>,
          |raw| ::protobuf::MapView::from_raw(::protobuf::__internal::Private, raw)
        )
    }
  }
  pub fn peer_attributes_mut(&mut self)
    -> ::protobuf::MapMut<'_, ::protobuf::ProtoString, ::protobuf::ProtoString> {
    unsafe {
      let raw_map = <Self as ::protobuf::__internal::runtime::UpbGetMessagePtrMut>::get_ptr_mut(self, ::protobuf::__internal::Private)
        .get_or_create_mutable_map_at_index(
          6, self.inner.arena()).unwrap();
      let inner = ::protobuf::__internal::runtime::InnerMapMut::new(
        raw_map, self.inner.arena());
      ::protobuf::MapMut::from_inner(::protobuf::__internal::Private, inner)
    }
  }
  pub fn set_peer_attributes(
      &mut self,
      src: impl ::protobuf::IntoProxied<::protobuf::Map<::protobuf::ProtoString, ::protobuf::ProtoString>>) {
    unsafe {
      ::protobuf::__internal::runtime::message_set_map_field(
        ::protobuf::AsMut::as_mut(self).inner,
        6,
        src);
    }
  }

}  // impl AltsContext

impl ::std::ops::Drop for AltsContext {
  #[inline]
  fn drop(&mut self) {
  }
}

impl ::std::clone::Clone for AltsContext {
  fn clone(&self) -> Self {
    self.as_view().to_owned()
  }
}

impl ::protobuf::AsView for AltsContext {
  type Proxied = Self;
  fn as_view(&self) -> AltsContextView<'_> {
    self.as_view()
  }
}

impl ::protobuf::AsMut for AltsContext {
  type MutProxied = Self;
  fn as_mut(&mut self) -> AltsContextMut<'_> {
    self.as_mut()
  }
}

unsafe impl ::protobuf::__internal::runtime::AssociatedMiniTable for AltsContext {
  fn mini_table() -> ::protobuf::__internal::runtime::MiniTablePtr {
    static ONCE_LOCK: ::std::sync::OnceLock<::protobuf::__internal::runtime::MiniTableInitPtr> =
        ::std::sync::OnceLock::new();
    unsafe {
      ONCE_LOCK.get_or_init(|| {
        super::grpc_gcp_altscontext_proto::grpc__gcp__AltsContext_msg_init.0 =
            ::protobuf::__internal::runtime::build_mini_table("$1X1X.P1X1X3G");
        ::protobuf::__internal::runtime::link_mini_table(
            super::grpc_gcp_altscontext_proto::grpc__gcp__AltsContext_msg_init.0, &[<super::grpc_gcp_transport_security_common_proto::RpcProtocolVersions as ::protobuf::__internal::runtime::AssociatedMiniTable>::mini_table(),
            <super::grpc_gcp_altscontext_proto::alts_context::PeerAttributesEntry as ::protobuf::__internal::runtime::AssociatedMiniTable>::mini_table(),
            ], &[]);
        ::protobuf::__internal::runtime::MiniTableInitPtr(super::grpc_gcp_altscontext_proto::grpc__gcp__AltsContext_msg_init.0)
      }).0
    }
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetArena for AltsContext {
  fn get_arena(&mut self, _private: ::protobuf::__internal::Private) -> &::protobuf::__internal::runtime::Arena {
    self.inner.arena()
  }
}

unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtrMut for AltsContext {
  type Msg = AltsContext;
  fn get_ptr_mut(&mut self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<AltsContext> {
    self.inner.ptr_mut()
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtr for AltsContext {
  type Msg = AltsContext;
  fn get_ptr(&self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<AltsContext> {
    self.inner.ptr()
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtrMut for AltsContextMut<'_> {
  type Msg = AltsContext;
  fn get_ptr_mut(&mut self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<AltsContext> {
    self.inner.ptr_mut()
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtr for AltsContextMut<'_> {
  type Msg = AltsContext;
  fn get_ptr(&self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<AltsContext> {
    self.inner.ptr()
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtr for AltsContextView<'_> {
  type Msg = AltsContext;
  fn get_ptr(&self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<AltsContext> {
    self.inner.ptr()
  }
}

unsafe impl ::protobuf::__internal::runtime::UpbGetArena for AltsContextMut<'_> {
  fn get_arena(&mut self, _private: ::protobuf::__internal::Private) -> &::protobuf::__internal::runtime::Arena {
    self.inner.arena()
  }
}

pub mod alts_context {// This variable must not be referenced except by protobuf generated
// code.
pub(crate) static mut grpc__gcp__AltsContext__PeerAttributesEntry_msg_init: ::protobuf::__internal::runtime::MiniTableInitPtr =
    ::protobuf::__internal::runtime::MiniTableInitPtr(::protobuf::__internal::runtime::MiniTablePtr::dangling());
#[allow(dead_code)]
pub(super) struct PeerAttributesEntry;

unsafe impl ::protobuf::__internal::runtime::AssociatedMiniTable for PeerAttributesEntry {
  fn mini_table() -> ::protobuf::__internal::runtime::MiniTablePtr {
    static ONCE_LOCK: ::std::sync::OnceLock<::protobuf::__internal::runtime::MiniTableInitPtr> =
        ::std::sync::OnceLock::new();
    unsafe {
      ONCE_LOCK.get_or_init(|| {
        super::super::grpc_gcp_altscontext_proto::alts_context::grpc__gcp__AltsContext__PeerAttributesEntry_msg_init.0 =
            ::protobuf::__internal::runtime::build_mini_table("%1X1X");
        ::protobuf::__internal::runtime::link_mini_table(
            super::super::grpc_gcp_altscontext_proto::alts_context::grpc__gcp__AltsContext__PeerAttributesEntry_msg_init.0, &[], &[]);
        ::protobuf::__internal::runtime::MiniTableInitPtr(super::super::grpc_gcp_altscontext_proto::alts_context::grpc__gcp__AltsContext__PeerAttributesEntry_msg_init.0)
      }).0
    }
  }
}

}  // pub mod alts_context


