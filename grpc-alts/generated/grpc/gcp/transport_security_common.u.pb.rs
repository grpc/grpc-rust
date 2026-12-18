const _: () = ::protobuf::__internal::assert_compatible_gencode_version("0.36.2-release");
// This variable must not be referenced except by protobuf generated
// code.
pub(crate) static mut grpc__gcp__RpcProtocolVersions_msg_init: ::protobuf::__internal::runtime::MiniTableInitPtr =
    ::protobuf::__internal::runtime::MiniTableInitPtr(::protobuf::__internal::runtime::MiniTablePtr::dangling());
#[allow(non_camel_case_types)]
pub struct RpcProtocolVersions {
  inner: ::protobuf::__internal::runtime::OwnedMessageInner<RpcProtocolVersions>
}

impl ::protobuf::Message for RpcProtocolVersions {
  type MessageView<'msg> = RpcProtocolVersionsView<'msg>;
  type MessageMut<'msg> = RpcProtocolVersionsMut<'msg>;
}

impl ::std::default::Default for RpcProtocolVersions {
  fn default() -> Self {
    Self::new()
  }
}

impl ::std::fmt::Debug for RpcProtocolVersions {
  fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
    write!(f, "{}", ::protobuf::__internal::runtime::debug_string(self))
  }
}

// SAFETY:
// - `RpcProtocolVersions` is `Sync` because it does not implement interior mutability.
//    Neither does `RpcProtocolVersionsMut`.
unsafe impl ::std::marker::Sync for RpcProtocolVersions {}

// SAFETY:
// - `RpcProtocolVersions` is `Send` because it uniquely owns its arena and does
//   not use thread-local data.
unsafe impl ::std::marker::Send for RpcProtocolVersions {}

impl ::protobuf::Proxied for RpcProtocolVersions {
  type View<'msg> = RpcProtocolVersionsView<'msg>;
}

impl ::protobuf::__internal::SealedInternal for RpcProtocolVersions {}

impl ::protobuf::MutProxied for RpcProtocolVersions {
  type Mut<'msg> = RpcProtocolVersionsMut<'msg>;
}

#[derive(Copy, Clone)]
#[allow(dead_code)]
pub struct RpcProtocolVersionsView<'msg> {
  inner: ::protobuf::__internal::runtime::MessageViewInner<'msg, RpcProtocolVersions>,
}

impl<'msg> ::protobuf::__internal::SealedInternal for RpcProtocolVersionsView<'msg> {}

impl<'msg> ::protobuf::MessageView<'msg> for RpcProtocolVersionsView<'msg> {
  type Message = RpcProtocolVersions;
}

impl ::std::fmt::Debug for RpcProtocolVersionsView<'_> {
  fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
    write!(f, "{}", ::protobuf::__internal::runtime::debug_string(self))
  }
}

impl ::std::default::Default for RpcProtocolVersionsView<'_> {
  fn default() -> RpcProtocolVersionsView<'static> {
    ::protobuf::__internal::runtime::MessageViewInner::default().into()
  }
}

impl<'msg> From<::protobuf::__internal::runtime::MessageViewInner<'msg, RpcProtocolVersions>> for RpcProtocolVersionsView<'msg> {
  fn from(inner: ::protobuf::__internal::runtime::MessageViewInner<'msg, RpcProtocolVersions>) -> Self {
    Self { inner }
  }
}

#[allow(dead_code)]
impl<'msg> RpcProtocolVersionsView<'msg> {

  pub fn to_owned(&self) -> RpcProtocolVersions {
    ::protobuf::IntoProxied::into_proxied(*self, ::protobuf::__internal::Private)
  }

  // max_rpc_version: optional message grpc.gcp.RpcProtocolVersions.Version
  pub fn has_max_rpc_version(self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(0)
    }
  }
  pub fn max_rpc_version_opt(self) -> ::std::option::Option<super::grpc_gcp_transport_security_common_proto::rpc_protocol_versions::VersionView<'msg>> {
    self.has_max_rpc_version().then(|| self.max_rpc_version())
  }
  pub fn max_rpc_version(self) -> super::grpc_gcp_transport_security_common_proto::rpc_protocol_versions::VersionView<'msg> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(0)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(super::grpc_gcp_transport_security_common_proto::rpc_protocol_versions::VersionView::default())
  }

  // min_rpc_version: optional message grpc.gcp.RpcProtocolVersions.Version
  pub fn has_min_rpc_version(self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(1)
    }
  }
  pub fn min_rpc_version_opt(self) -> ::std::option::Option<super::grpc_gcp_transport_security_common_proto::rpc_protocol_versions::VersionView<'msg>> {
    self.has_min_rpc_version().then(|| self.min_rpc_version())
  }
  pub fn min_rpc_version(self) -> super::grpc_gcp_transport_security_common_proto::rpc_protocol_versions::VersionView<'msg> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(1)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(super::grpc_gcp_transport_security_common_proto::rpc_protocol_versions::VersionView::default())
  }

}

// SAFETY:
// - `RpcProtocolVersionsView` is `Sync` because it does not support mutation.
unsafe impl ::std::marker::Sync for RpcProtocolVersionsView<'_> {}

// SAFETY:
// - `RpcProtocolVersionsView` is `Send` because while its alive a `RpcProtocolVersionsMut` cannot.
// - `RpcProtocolVersionsView` does not use thread-local data.
unsafe impl ::std::marker::Send for RpcProtocolVersionsView<'_> {}

impl<'msg> ::protobuf::AsView for RpcProtocolVersionsView<'msg> {
  type Proxied = RpcProtocolVersions;
  fn as_view(&self) -> ::protobuf::View<'msg, RpcProtocolVersions> {
    *self
  }
}

impl<'msg> ::protobuf::IntoView<'msg> for RpcProtocolVersionsView<'msg> {
  fn into_view<'shorter>(self) -> RpcProtocolVersionsView<'shorter>
  where
      'msg: 'shorter {
    self
  }
}

impl<'msg> ::protobuf::IntoProxied<RpcProtocolVersions> for RpcProtocolVersionsView<'msg> {
  fn into_proxied(self, _private: ::protobuf::__internal::Private) -> RpcProtocolVersions {
    let mut dst = RpcProtocolVersions::new();
    assert!(unsafe {
      dst.inner.ptr_mut().deep_copy(self.inner.ptr(), dst.inner.arena())
    });
    dst
  }
}

impl<'msg> ::protobuf::IntoProxied<RpcProtocolVersions> for RpcProtocolVersionsMut<'msg> {
  fn into_proxied(self, _private: ::protobuf::__internal::Private) -> RpcProtocolVersions {
    ::protobuf::IntoProxied::into_proxied(::protobuf::IntoView::into_view(self), _private)
  }
}

impl ::protobuf::__internal::EntityType for RpcProtocolVersions {
    type Tag = ::protobuf::__internal::entity_tag::MessageTag;
}

impl<'msg> ::protobuf::__internal::EntityType for RpcProtocolVersionsView<'msg> {
    type Tag = ::protobuf::__internal::entity_tag::ViewProxyTag;
}

impl<'msg> ::protobuf::__internal::EntityType for RpcProtocolVersionsMut<'msg> {
    type Tag = ::protobuf::__internal::entity_tag::MutProxyTag;
}

#[allow(dead_code)]
#[allow(non_camel_case_types)]
pub struct RpcProtocolVersionsMut<'msg> {
  inner: ::protobuf::__internal::runtime::MessageMutInner<'msg, RpcProtocolVersions>,
}

impl<'msg> ::protobuf::__internal::SealedInternal for RpcProtocolVersionsMut<'msg> {}

impl<'msg> ::protobuf::MessageMut<'msg> for RpcProtocolVersionsMut<'msg> {
  type Message = RpcProtocolVersions;
}

impl ::std::fmt::Debug for RpcProtocolVersionsMut<'_> {
  fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
    write!(f, "{}", ::protobuf::__internal::runtime::debug_string(self))
  }
}

impl<'msg> From<::protobuf::__internal::runtime::MessageMutInner<'msg, RpcProtocolVersions>> for RpcProtocolVersionsMut<'msg> {
  fn from(inner: ::protobuf::__internal::runtime::MessageMutInner<'msg, RpcProtocolVersions>) -> Self {
    Self { inner }
  }
}

#[allow(dead_code)]
impl<'msg> RpcProtocolVersionsMut<'msg> {

  #[doc(hidden)]
  pub fn as_message_mut_inner(&mut self, _private: ::protobuf::__internal::Private)
    -> ::protobuf::__internal::runtime::MessageMutInner<'msg, RpcProtocolVersions> {
    self.inner.reborrow()
  }

  pub fn to_owned(&self) -> RpcProtocolVersions {
    ::protobuf::AsView::as_view(self).to_owned()
  }

  // max_rpc_version: optional message grpc.gcp.RpcProtocolVersions.Version
  pub fn has_max_rpc_version(&self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(0)
    }
  }
  pub fn clear_max_rpc_version(&mut self) {
    unsafe {
      self.inner.ptr().clear_field_at_index(
        0
      );
    }
  }
  pub fn max_rpc_version_opt(&self) -> ::std::option::Option<super::grpc_gcp_transport_security_common_proto::rpc_protocol_versions::VersionView<'_>> {
    self.has_max_rpc_version().then(|| self.max_rpc_version())
  }
  pub fn max_rpc_version(&self) -> super::grpc_gcp_transport_security_common_proto::rpc_protocol_versions::VersionView<'_> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(0)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(super::grpc_gcp_transport_security_common_proto::rpc_protocol_versions::VersionView::default())
  }
  pub fn max_rpc_version_mut(&mut self) -> super::grpc_gcp_transport_security_common_proto::rpc_protocol_versions::VersionMut<'_> {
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
  pub fn set_max_rpc_version(&mut self,
    val: impl ::protobuf::IntoProxied<super::grpc_gcp_transport_security_common_proto::rpc_protocol_versions::Version>) {

    unsafe {
      ::protobuf::__internal::runtime::message_set_sub_message(
        ::protobuf::AsMut::as_mut(self).inner,
        0,
        val
      );
    }
  }

  // min_rpc_version: optional message grpc.gcp.RpcProtocolVersions.Version
  pub fn has_min_rpc_version(&self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(1)
    }
  }
  pub fn clear_min_rpc_version(&mut self) {
    unsafe {
      self.inner.ptr().clear_field_at_index(
        1
      );
    }
  }
  pub fn min_rpc_version_opt(&self) -> ::std::option::Option<super::grpc_gcp_transport_security_common_proto::rpc_protocol_versions::VersionView<'_>> {
    self.has_min_rpc_version().then(|| self.min_rpc_version())
  }
  pub fn min_rpc_version(&self) -> super::grpc_gcp_transport_security_common_proto::rpc_protocol_versions::VersionView<'_> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(1)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(super::grpc_gcp_transport_security_common_proto::rpc_protocol_versions::VersionView::default())
  }
  pub fn min_rpc_version_mut(&mut self) -> super::grpc_gcp_transport_security_common_proto::rpc_protocol_versions::VersionMut<'_> {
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
  pub fn set_min_rpc_version(&mut self,
    val: impl ::protobuf::IntoProxied<super::grpc_gcp_transport_security_common_proto::rpc_protocol_versions::Version>) {

    unsafe {
      ::protobuf::__internal::runtime::message_set_sub_message(
        ::protobuf::AsMut::as_mut(self).inner,
        1,
        val
      );
    }
  }

}

// SAFETY:
// - `RpcProtocolVersionsMut` does not perform any shared mutation.
unsafe impl ::std::marker::Send for RpcProtocolVersionsMut<'_> {}

// SAFETY:
// - `RpcProtocolVersionsMut` does not perform any shared mutation.
unsafe impl ::std::marker::Sync for RpcProtocolVersionsMut<'_> {}

impl<'msg> ::protobuf::AsView for RpcProtocolVersionsMut<'msg> {
  type Proxied = RpcProtocolVersions;
  fn as_view(&self) -> ::protobuf::View<'_, RpcProtocolVersions> {
    self.inner.as_view().into()
  }
}

impl<'msg> ::protobuf::IntoView<'msg> for RpcProtocolVersionsMut<'msg> {
  fn into_view<'shorter>(self) -> ::protobuf::View<'shorter, RpcProtocolVersions>
  where
      'msg: 'shorter {
    self.inner.as_view().into()
  }
}

impl<'msg> ::protobuf::AsMut for RpcProtocolVersionsMut<'msg> {
  type MutProxied = RpcProtocolVersions;
  fn as_mut(&mut self) -> RpcProtocolVersionsMut<'msg> {
    self.inner.reborrow().into()
  }
}

impl<'msg> ::protobuf::IntoMut<'msg> for RpcProtocolVersionsMut<'msg> {
  fn into_mut<'shorter>(self) -> RpcProtocolVersionsMut<'shorter>
  where
      'msg: 'shorter {
    self
  }
}

#[allow(dead_code)]
impl RpcProtocolVersions {
  pub fn new() -> Self {
    Self { inner: ::protobuf::__internal::runtime::OwnedMessageInner::<Self>::new() }
  }


  #[doc(hidden)]
  pub fn as_message_mut_inner(&mut self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessageMutInner<'_, RpcProtocolVersions> {
    ::protobuf::__internal::runtime::MessageMutInner::mut_of_owned(&mut self.inner)
  }

  pub fn as_view(&self) -> RpcProtocolVersionsView<'_> {
    ::protobuf::__internal::runtime::MessageViewInner::view_of_owned(&self.inner).into()
  }

  pub fn as_mut(&mut self) -> RpcProtocolVersionsMut<'_> {
    ::protobuf::__internal::runtime::MessageMutInner::mut_of_owned(&mut self.inner).into()
  }

  // max_rpc_version: optional message grpc.gcp.RpcProtocolVersions.Version
  pub fn has_max_rpc_version(&self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(0)
    }
  }
  pub fn clear_max_rpc_version(&mut self) {
    unsafe {
      self.inner.ptr().clear_field_at_index(
        0
      );
    }
  }
  pub fn max_rpc_version_opt(&self) -> ::std::option::Option<super::grpc_gcp_transport_security_common_proto::rpc_protocol_versions::VersionView<'_>> {
    self.has_max_rpc_version().then(|| self.max_rpc_version())
  }
  pub fn max_rpc_version(&self) -> super::grpc_gcp_transport_security_common_proto::rpc_protocol_versions::VersionView<'_> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(0)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(super::grpc_gcp_transport_security_common_proto::rpc_protocol_versions::VersionView::default())
  }
  pub fn max_rpc_version_mut(&mut self) -> super::grpc_gcp_transport_security_common_proto::rpc_protocol_versions::VersionMut<'_> {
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
  pub fn set_max_rpc_version(&mut self,
    val: impl ::protobuf::IntoProxied<super::grpc_gcp_transport_security_common_proto::rpc_protocol_versions::Version>) {

    unsafe {
      ::protobuf::__internal::runtime::message_set_sub_message(
        ::protobuf::AsMut::as_mut(self).inner,
        0,
        val
      );
    }
  }

  // min_rpc_version: optional message grpc.gcp.RpcProtocolVersions.Version
  pub fn has_min_rpc_version(&self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(1)
    }
  }
  pub fn clear_min_rpc_version(&mut self) {
    unsafe {
      self.inner.ptr().clear_field_at_index(
        1
      );
    }
  }
  pub fn min_rpc_version_opt(&self) -> ::std::option::Option<super::grpc_gcp_transport_security_common_proto::rpc_protocol_versions::VersionView<'_>> {
    self.has_min_rpc_version().then(|| self.min_rpc_version())
  }
  pub fn min_rpc_version(&self) -> super::grpc_gcp_transport_security_common_proto::rpc_protocol_versions::VersionView<'_> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(1)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(super::grpc_gcp_transport_security_common_proto::rpc_protocol_versions::VersionView::default())
  }
  pub fn min_rpc_version_mut(&mut self) -> super::grpc_gcp_transport_security_common_proto::rpc_protocol_versions::VersionMut<'_> {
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
  pub fn set_min_rpc_version(&mut self,
    val: impl ::protobuf::IntoProxied<super::grpc_gcp_transport_security_common_proto::rpc_protocol_versions::Version>) {

    unsafe {
      ::protobuf::__internal::runtime::message_set_sub_message(
        ::protobuf::AsMut::as_mut(self).inner,
        1,
        val
      );
    }
  }

}  // impl RpcProtocolVersions

impl ::std::ops::Drop for RpcProtocolVersions {
  #[inline]
  fn drop(&mut self) {
  }
}

impl ::std::clone::Clone for RpcProtocolVersions {
  fn clone(&self) -> Self {
    self.as_view().to_owned()
  }
}

impl ::protobuf::AsView for RpcProtocolVersions {
  type Proxied = Self;
  fn as_view(&self) -> RpcProtocolVersionsView<'_> {
    self.as_view()
  }
}

impl ::protobuf::AsMut for RpcProtocolVersions {
  type MutProxied = Self;
  fn as_mut(&mut self) -> RpcProtocolVersionsMut<'_> {
    self.as_mut()
  }
}

unsafe impl ::protobuf::__internal::runtime::AssociatedMiniTable for RpcProtocolVersions {
  fn mini_table() -> ::protobuf::__internal::runtime::MiniTablePtr {
    static ONCE_LOCK: ::std::sync::OnceLock<::protobuf::__internal::runtime::MiniTableInitPtr> =
        ::std::sync::OnceLock::new();
    unsafe {
      ONCE_LOCK.get_or_init(|| {
        super::grpc_gcp_transport_security_common_proto::grpc__gcp__RpcProtocolVersions_msg_init.0 =
            ::protobuf::__internal::runtime::build_mini_table("$33");
        ::protobuf::__internal::runtime::link_mini_table(
            super::grpc_gcp_transport_security_common_proto::grpc__gcp__RpcProtocolVersions_msg_init.0, &[<super::grpc_gcp_transport_security_common_proto::rpc_protocol_versions::Version as ::protobuf::__internal::runtime::AssociatedMiniTable>::mini_table(),
            <super::grpc_gcp_transport_security_common_proto::rpc_protocol_versions::Version as ::protobuf::__internal::runtime::AssociatedMiniTable>::mini_table(),
            ], &[]);
        ::protobuf::__internal::runtime::MiniTableInitPtr(super::grpc_gcp_transport_security_common_proto::grpc__gcp__RpcProtocolVersions_msg_init.0)
      }).0
    }
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetArena for RpcProtocolVersions {
  fn get_arena(&mut self, _private: ::protobuf::__internal::Private) -> &::protobuf::__internal::runtime::Arena {
    self.inner.arena()
  }
}

unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtrMut for RpcProtocolVersions {
  type Msg = RpcProtocolVersions;
  fn get_ptr_mut(&mut self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<RpcProtocolVersions> {
    self.inner.ptr_mut()
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtr for RpcProtocolVersions {
  type Msg = RpcProtocolVersions;
  fn get_ptr(&self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<RpcProtocolVersions> {
    self.inner.ptr()
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtrMut for RpcProtocolVersionsMut<'_> {
  type Msg = RpcProtocolVersions;
  fn get_ptr_mut(&mut self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<RpcProtocolVersions> {
    self.inner.ptr_mut()
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtr for RpcProtocolVersionsMut<'_> {
  type Msg = RpcProtocolVersions;
  fn get_ptr(&self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<RpcProtocolVersions> {
    self.inner.ptr()
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtr for RpcProtocolVersionsView<'_> {
  type Msg = RpcProtocolVersions;
  fn get_ptr(&self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<RpcProtocolVersions> {
    self.inner.ptr()
  }
}

unsafe impl ::protobuf::__internal::runtime::UpbGetArena for RpcProtocolVersionsMut<'_> {
  fn get_arena(&mut self, _private: ::protobuf::__internal::Private) -> &::protobuf::__internal::runtime::Arena {
    self.inner.arena()
  }
}

pub mod rpc_protocol_versions {// This variable must not be referenced except by protobuf generated
// code.
pub(crate) static mut grpc__gcp__RpcProtocolVersions__Version_msg_init: ::protobuf::__internal::runtime::MiniTableInitPtr =
    ::protobuf::__internal::runtime::MiniTableInitPtr(::protobuf::__internal::runtime::MiniTablePtr::dangling());
#[allow(non_camel_case_types)]
pub struct Version {
  inner: ::protobuf::__internal::runtime::OwnedMessageInner<Version>
}

impl ::protobuf::Message for Version {
  type MessageView<'msg> = VersionView<'msg>;
  type MessageMut<'msg> = VersionMut<'msg>;
}

impl ::std::default::Default for Version {
  fn default() -> Self {
    Self::new()
  }
}

impl ::std::fmt::Debug for Version {
  fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
    write!(f, "{}", ::protobuf::__internal::runtime::debug_string(self))
  }
}

// SAFETY:
// - `Version` is `Sync` because it does not implement interior mutability.
//    Neither does `VersionMut`.
unsafe impl ::std::marker::Sync for Version {}

// SAFETY:
// - `Version` is `Send` because it uniquely owns its arena and does
//   not use thread-local data.
unsafe impl ::std::marker::Send for Version {}

impl ::protobuf::Proxied for Version {
  type View<'msg> = VersionView<'msg>;
}

impl ::protobuf::__internal::SealedInternal for Version {}

impl ::protobuf::MutProxied for Version {
  type Mut<'msg> = VersionMut<'msg>;
}

#[derive(Copy, Clone)]
#[allow(dead_code)]
pub struct VersionView<'msg> {
  inner: ::protobuf::__internal::runtime::MessageViewInner<'msg, Version>,
}

impl<'msg> ::protobuf::__internal::SealedInternal for VersionView<'msg> {}

impl<'msg> ::protobuf::MessageView<'msg> for VersionView<'msg> {
  type Message = Version;
}

impl ::std::fmt::Debug for VersionView<'_> {
  fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
    write!(f, "{}", ::protobuf::__internal::runtime::debug_string(self))
  }
}

impl ::std::default::Default for VersionView<'_> {
  fn default() -> VersionView<'static> {
    ::protobuf::__internal::runtime::MessageViewInner::default().into()
  }
}

impl<'msg> From<::protobuf::__internal::runtime::MessageViewInner<'msg, Version>> for VersionView<'msg> {
  fn from(inner: ::protobuf::__internal::runtime::MessageViewInner<'msg, Version>) -> Self {
    Self { inner }
  }
}

#[allow(dead_code)]
impl<'msg> VersionView<'msg> {

  pub fn to_owned(&self) -> Version {
    ::protobuf::IntoProxied::into_proxied(*self, ::protobuf::__internal::Private)
  }

  // major: optional uint32
  pub fn major(self) -> u32 {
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

  // minor: optional uint32
  pub fn minor(self) -> u32 {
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
// - `VersionView` is `Sync` because it does not support mutation.
unsafe impl ::std::marker::Sync for VersionView<'_> {}

// SAFETY:
// - `VersionView` is `Send` because while its alive a `VersionMut` cannot.
// - `VersionView` does not use thread-local data.
unsafe impl ::std::marker::Send for VersionView<'_> {}

impl<'msg> ::protobuf::AsView for VersionView<'msg> {
  type Proxied = Version;
  fn as_view(&self) -> ::protobuf::View<'msg, Version> {
    *self
  }
}

impl<'msg> ::protobuf::IntoView<'msg> for VersionView<'msg> {
  fn into_view<'shorter>(self) -> VersionView<'shorter>
  where
      'msg: 'shorter {
    self
  }
}

impl<'msg> ::protobuf::IntoProxied<Version> for VersionView<'msg> {
  fn into_proxied(self, _private: ::protobuf::__internal::Private) -> Version {
    let mut dst = Version::new();
    assert!(unsafe {
      dst.inner.ptr_mut().deep_copy(self.inner.ptr(), dst.inner.arena())
    });
    dst
  }
}

impl<'msg> ::protobuf::IntoProxied<Version> for VersionMut<'msg> {
  fn into_proxied(self, _private: ::protobuf::__internal::Private) -> Version {
    ::protobuf::IntoProxied::into_proxied(::protobuf::IntoView::into_view(self), _private)
  }
}

impl ::protobuf::__internal::EntityType for Version {
    type Tag = ::protobuf::__internal::entity_tag::MessageTag;
}

impl<'msg> ::protobuf::__internal::EntityType for VersionView<'msg> {
    type Tag = ::protobuf::__internal::entity_tag::ViewProxyTag;
}

impl<'msg> ::protobuf::__internal::EntityType for VersionMut<'msg> {
    type Tag = ::protobuf::__internal::entity_tag::MutProxyTag;
}

#[allow(dead_code)]
#[allow(non_camel_case_types)]
pub struct VersionMut<'msg> {
  inner: ::protobuf::__internal::runtime::MessageMutInner<'msg, Version>,
}

impl<'msg> ::protobuf::__internal::SealedInternal for VersionMut<'msg> {}

impl<'msg> ::protobuf::MessageMut<'msg> for VersionMut<'msg> {
  type Message = Version;
}

impl ::std::fmt::Debug for VersionMut<'_> {
  fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
    write!(f, "{}", ::protobuf::__internal::runtime::debug_string(self))
  }
}

impl<'msg> From<::protobuf::__internal::runtime::MessageMutInner<'msg, Version>> for VersionMut<'msg> {
  fn from(inner: ::protobuf::__internal::runtime::MessageMutInner<'msg, Version>) -> Self {
    Self { inner }
  }
}

#[allow(dead_code)]
impl<'msg> VersionMut<'msg> {

  #[doc(hidden)]
  pub fn as_message_mut_inner(&mut self, _private: ::protobuf::__internal::Private)
    -> ::protobuf::__internal::runtime::MessageMutInner<'msg, Version> {
    self.inner.reborrow()
  }

  pub fn to_owned(&self) -> Version {
    ::protobuf::AsView::as_view(self).to_owned()
  }

  // major: optional uint32
  pub fn major(&self) -> u32 {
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
  pub fn set_major(&mut self, val: u32) {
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

  // minor: optional uint32
  pub fn minor(&self) -> u32 {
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
  pub fn set_minor(&mut self, val: u32) {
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
// - `VersionMut` does not perform any shared mutation.
unsafe impl ::std::marker::Send for VersionMut<'_> {}

// SAFETY:
// - `VersionMut` does not perform any shared mutation.
unsafe impl ::std::marker::Sync for VersionMut<'_> {}

impl<'msg> ::protobuf::AsView for VersionMut<'msg> {
  type Proxied = Version;
  fn as_view(&self) -> ::protobuf::View<'_, Version> {
    self.inner.as_view().into()
  }
}

impl<'msg> ::protobuf::IntoView<'msg> for VersionMut<'msg> {
  fn into_view<'shorter>(self) -> ::protobuf::View<'shorter, Version>
  where
      'msg: 'shorter {
    self.inner.as_view().into()
  }
}

impl<'msg> ::protobuf::AsMut for VersionMut<'msg> {
  type MutProxied = Version;
  fn as_mut(&mut self) -> VersionMut<'msg> {
    self.inner.reborrow().into()
  }
}

impl<'msg> ::protobuf::IntoMut<'msg> for VersionMut<'msg> {
  fn into_mut<'shorter>(self) -> VersionMut<'shorter>
  where
      'msg: 'shorter {
    self
  }
}

#[allow(dead_code)]
impl Version {
  pub fn new() -> Self {
    Self { inner: ::protobuf::__internal::runtime::OwnedMessageInner::<Self>::new() }
  }


  #[doc(hidden)]
  pub fn as_message_mut_inner(&mut self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessageMutInner<'_, Version> {
    ::protobuf::__internal::runtime::MessageMutInner::mut_of_owned(&mut self.inner)
  }

  pub fn as_view(&self) -> VersionView<'_> {
    ::protobuf::__internal::runtime::MessageViewInner::view_of_owned(&self.inner).into()
  }

  pub fn as_mut(&mut self) -> VersionMut<'_> {
    ::protobuf::__internal::runtime::MessageMutInner::mut_of_owned(&mut self.inner).into()
  }

  // major: optional uint32
  pub fn major(&self) -> u32 {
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
  pub fn set_major(&mut self, val: u32) {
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

  // minor: optional uint32
  pub fn minor(&self) -> u32 {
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
  pub fn set_minor(&mut self, val: u32) {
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

}  // impl Version

impl ::std::ops::Drop for Version {
  #[inline]
  fn drop(&mut self) {
  }
}

impl ::std::clone::Clone for Version {
  fn clone(&self) -> Self {
    self.as_view().to_owned()
  }
}

impl ::protobuf::AsView for Version {
  type Proxied = Self;
  fn as_view(&self) -> VersionView<'_> {
    self.as_view()
  }
}

impl ::protobuf::AsMut for Version {
  type MutProxied = Self;
  fn as_mut(&mut self) -> VersionMut<'_> {
    self.as_mut()
  }
}

unsafe impl ::protobuf::__internal::runtime::AssociatedMiniTable for Version {
  fn mini_table() -> ::protobuf::__internal::runtime::MiniTablePtr {
    static ONCE_LOCK: ::std::sync::OnceLock<::protobuf::__internal::runtime::MiniTableInitPtr> =
        ::std::sync::OnceLock::new();
    unsafe {
      ONCE_LOCK.get_or_init(|| {
        super::super::grpc_gcp_transport_security_common_proto::rpc_protocol_versions::grpc__gcp__RpcProtocolVersions__Version_msg_init.0 =
            ::protobuf::__internal::runtime::build_mini_table("$)P)P");
        ::protobuf::__internal::runtime::link_mini_table(
            super::super::grpc_gcp_transport_security_common_proto::rpc_protocol_versions::grpc__gcp__RpcProtocolVersions__Version_msg_init.0, &[], &[]);
        ::protobuf::__internal::runtime::MiniTableInitPtr(super::super::grpc_gcp_transport_security_common_proto::rpc_protocol_versions::grpc__gcp__RpcProtocolVersions__Version_msg_init.0)
      }).0
    }
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetArena for Version {
  fn get_arena(&mut self, _private: ::protobuf::__internal::Private) -> &::protobuf::__internal::runtime::Arena {
    self.inner.arena()
  }
}

unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtrMut for Version {
  type Msg = Version;
  fn get_ptr_mut(&mut self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<Version> {
    self.inner.ptr_mut()
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtr for Version {
  type Msg = Version;
  fn get_ptr(&self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<Version> {
    self.inner.ptr()
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtrMut for VersionMut<'_> {
  type Msg = Version;
  fn get_ptr_mut(&mut self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<Version> {
    self.inner.ptr_mut()
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtr for VersionMut<'_> {
  type Msg = Version;
  fn get_ptr(&self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<Version> {
    self.inner.ptr()
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtr for VersionView<'_> {
  type Msg = Version;
  fn get_ptr(&self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<Version> {
    self.inner.ptr()
  }
}

unsafe impl ::protobuf::__internal::runtime::UpbGetArena for VersionMut<'_> {
  fn get_arena(&mut self, _private: ::protobuf::__internal::Private) -> &::protobuf::__internal::runtime::Arena {
    self.inner.arena()
  }
}



}  // pub mod rpc_protocol_versions


// This variable must not be referenced except by protobuf generated
// code.
pub(crate) static mut grpc__gcp__TransportProtocolPreferences_msg_init: ::protobuf::__internal::runtime::MiniTableInitPtr =
    ::protobuf::__internal::runtime::MiniTableInitPtr(::protobuf::__internal::runtime::MiniTablePtr::dangling());
#[allow(non_camel_case_types)]
pub struct TransportProtocolPreferences {
  inner: ::protobuf::__internal::runtime::OwnedMessageInner<TransportProtocolPreferences>
}

impl ::protobuf::Message for TransportProtocolPreferences {
  type MessageView<'msg> = TransportProtocolPreferencesView<'msg>;
  type MessageMut<'msg> = TransportProtocolPreferencesMut<'msg>;
}

impl ::std::default::Default for TransportProtocolPreferences {
  fn default() -> Self {
    Self::new()
  }
}

impl ::std::fmt::Debug for TransportProtocolPreferences {
  fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
    write!(f, "{}", ::protobuf::__internal::runtime::debug_string(self))
  }
}

// SAFETY:
// - `TransportProtocolPreferences` is `Sync` because it does not implement interior mutability.
//    Neither does `TransportProtocolPreferencesMut`.
unsafe impl ::std::marker::Sync for TransportProtocolPreferences {}

// SAFETY:
// - `TransportProtocolPreferences` is `Send` because it uniquely owns its arena and does
//   not use thread-local data.
unsafe impl ::std::marker::Send for TransportProtocolPreferences {}

impl ::protobuf::Proxied for TransportProtocolPreferences {
  type View<'msg> = TransportProtocolPreferencesView<'msg>;
}

impl ::protobuf::__internal::SealedInternal for TransportProtocolPreferences {}

impl ::protobuf::MutProxied for TransportProtocolPreferences {
  type Mut<'msg> = TransportProtocolPreferencesMut<'msg>;
}

#[derive(Copy, Clone)]
#[allow(dead_code)]
pub struct TransportProtocolPreferencesView<'msg> {
  inner: ::protobuf::__internal::runtime::MessageViewInner<'msg, TransportProtocolPreferences>,
}

impl<'msg> ::protobuf::__internal::SealedInternal for TransportProtocolPreferencesView<'msg> {}

impl<'msg> ::protobuf::MessageView<'msg> for TransportProtocolPreferencesView<'msg> {
  type Message = TransportProtocolPreferences;
}

impl ::std::fmt::Debug for TransportProtocolPreferencesView<'_> {
  fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
    write!(f, "{}", ::protobuf::__internal::runtime::debug_string(self))
  }
}

impl ::std::default::Default for TransportProtocolPreferencesView<'_> {
  fn default() -> TransportProtocolPreferencesView<'static> {
    ::protobuf::__internal::runtime::MessageViewInner::default().into()
  }
}

impl<'msg> From<::protobuf::__internal::runtime::MessageViewInner<'msg, TransportProtocolPreferences>> for TransportProtocolPreferencesView<'msg> {
  fn from(inner: ::protobuf::__internal::runtime::MessageViewInner<'msg, TransportProtocolPreferences>) -> Self {
    Self { inner }
  }
}

#[allow(dead_code)]
impl<'msg> TransportProtocolPreferencesView<'msg> {

  pub fn to_owned(&self) -> TransportProtocolPreferences {
    ::protobuf::IntoProxied::into_proxied(*self, ::protobuf::__internal::Private)
  }

  // transport_protocol: repeated string
  pub fn transport_protocol(self) -> ::protobuf::RepeatedView<'msg, ::protobuf::ProtoString> {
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

}

// SAFETY:
// - `TransportProtocolPreferencesView` is `Sync` because it does not support mutation.
unsafe impl ::std::marker::Sync for TransportProtocolPreferencesView<'_> {}

// SAFETY:
// - `TransportProtocolPreferencesView` is `Send` because while its alive a `TransportProtocolPreferencesMut` cannot.
// - `TransportProtocolPreferencesView` does not use thread-local data.
unsafe impl ::std::marker::Send for TransportProtocolPreferencesView<'_> {}

impl<'msg> ::protobuf::AsView for TransportProtocolPreferencesView<'msg> {
  type Proxied = TransportProtocolPreferences;
  fn as_view(&self) -> ::protobuf::View<'msg, TransportProtocolPreferences> {
    *self
  }
}

impl<'msg> ::protobuf::IntoView<'msg> for TransportProtocolPreferencesView<'msg> {
  fn into_view<'shorter>(self) -> TransportProtocolPreferencesView<'shorter>
  where
      'msg: 'shorter {
    self
  }
}

impl<'msg> ::protobuf::IntoProxied<TransportProtocolPreferences> for TransportProtocolPreferencesView<'msg> {
  fn into_proxied(self, _private: ::protobuf::__internal::Private) -> TransportProtocolPreferences {
    let mut dst = TransportProtocolPreferences::new();
    assert!(unsafe {
      dst.inner.ptr_mut().deep_copy(self.inner.ptr(), dst.inner.arena())
    });
    dst
  }
}

impl<'msg> ::protobuf::IntoProxied<TransportProtocolPreferences> for TransportProtocolPreferencesMut<'msg> {
  fn into_proxied(self, _private: ::protobuf::__internal::Private) -> TransportProtocolPreferences {
    ::protobuf::IntoProxied::into_proxied(::protobuf::IntoView::into_view(self), _private)
  }
}

impl ::protobuf::__internal::EntityType for TransportProtocolPreferences {
    type Tag = ::protobuf::__internal::entity_tag::MessageTag;
}

impl<'msg> ::protobuf::__internal::EntityType for TransportProtocolPreferencesView<'msg> {
    type Tag = ::protobuf::__internal::entity_tag::ViewProxyTag;
}

impl<'msg> ::protobuf::__internal::EntityType for TransportProtocolPreferencesMut<'msg> {
    type Tag = ::protobuf::__internal::entity_tag::MutProxyTag;
}

#[allow(dead_code)]
#[allow(non_camel_case_types)]
pub struct TransportProtocolPreferencesMut<'msg> {
  inner: ::protobuf::__internal::runtime::MessageMutInner<'msg, TransportProtocolPreferences>,
}

impl<'msg> ::protobuf::__internal::SealedInternal for TransportProtocolPreferencesMut<'msg> {}

impl<'msg> ::protobuf::MessageMut<'msg> for TransportProtocolPreferencesMut<'msg> {
  type Message = TransportProtocolPreferences;
}

impl ::std::fmt::Debug for TransportProtocolPreferencesMut<'_> {
  fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
    write!(f, "{}", ::protobuf::__internal::runtime::debug_string(self))
  }
}

impl<'msg> From<::protobuf::__internal::runtime::MessageMutInner<'msg, TransportProtocolPreferences>> for TransportProtocolPreferencesMut<'msg> {
  fn from(inner: ::protobuf::__internal::runtime::MessageMutInner<'msg, TransportProtocolPreferences>) -> Self {
    Self { inner }
  }
}

#[allow(dead_code)]
impl<'msg> TransportProtocolPreferencesMut<'msg> {

  #[doc(hidden)]
  pub fn as_message_mut_inner(&mut self, _private: ::protobuf::__internal::Private)
    -> ::protobuf::__internal::runtime::MessageMutInner<'msg, TransportProtocolPreferences> {
    self.inner.reborrow()
  }

  pub fn to_owned(&self) -> TransportProtocolPreferences {
    ::protobuf::AsView::as_view(self).to_owned()
  }

  // transport_protocol: repeated string
  pub fn transport_protocol(&self) -> ::protobuf::RepeatedView<'_, ::protobuf::ProtoString> {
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
  pub fn transport_protocol_mut(&mut self) -> ::protobuf::RepeatedMut<'_, ::protobuf::ProtoString> {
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
  pub fn set_transport_protocol(&mut self, src: impl ::protobuf::IntoProxied<::protobuf::Repeated<::protobuf::ProtoString>>) {
    unsafe {
      ::protobuf::__internal::runtime::message_set_repeated_field(
        ::protobuf::AsMut::as_mut(self).inner,
        0,
        src);
    }
  }

}

// SAFETY:
// - `TransportProtocolPreferencesMut` does not perform any shared mutation.
unsafe impl ::std::marker::Send for TransportProtocolPreferencesMut<'_> {}

// SAFETY:
// - `TransportProtocolPreferencesMut` does not perform any shared mutation.
unsafe impl ::std::marker::Sync for TransportProtocolPreferencesMut<'_> {}

impl<'msg> ::protobuf::AsView for TransportProtocolPreferencesMut<'msg> {
  type Proxied = TransportProtocolPreferences;
  fn as_view(&self) -> ::protobuf::View<'_, TransportProtocolPreferences> {
    self.inner.as_view().into()
  }
}

impl<'msg> ::protobuf::IntoView<'msg> for TransportProtocolPreferencesMut<'msg> {
  fn into_view<'shorter>(self) -> ::protobuf::View<'shorter, TransportProtocolPreferences>
  where
      'msg: 'shorter {
    self.inner.as_view().into()
  }
}

impl<'msg> ::protobuf::AsMut for TransportProtocolPreferencesMut<'msg> {
  type MutProxied = TransportProtocolPreferences;
  fn as_mut(&mut self) -> TransportProtocolPreferencesMut<'msg> {
    self.inner.reborrow().into()
  }
}

impl<'msg> ::protobuf::IntoMut<'msg> for TransportProtocolPreferencesMut<'msg> {
  fn into_mut<'shorter>(self) -> TransportProtocolPreferencesMut<'shorter>
  where
      'msg: 'shorter {
    self
  }
}

#[allow(dead_code)]
impl TransportProtocolPreferences {
  pub fn new() -> Self {
    Self { inner: ::protobuf::__internal::runtime::OwnedMessageInner::<Self>::new() }
  }


  #[doc(hidden)]
  pub fn as_message_mut_inner(&mut self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessageMutInner<'_, TransportProtocolPreferences> {
    ::protobuf::__internal::runtime::MessageMutInner::mut_of_owned(&mut self.inner)
  }

  pub fn as_view(&self) -> TransportProtocolPreferencesView<'_> {
    ::protobuf::__internal::runtime::MessageViewInner::view_of_owned(&self.inner).into()
  }

  pub fn as_mut(&mut self) -> TransportProtocolPreferencesMut<'_> {
    ::protobuf::__internal::runtime::MessageMutInner::mut_of_owned(&mut self.inner).into()
  }

  // transport_protocol: repeated string
  pub fn transport_protocol(&self) -> ::protobuf::RepeatedView<'_, ::protobuf::ProtoString> {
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
  pub fn transport_protocol_mut(&mut self) -> ::protobuf::RepeatedMut<'_, ::protobuf::ProtoString> {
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
  pub fn set_transport_protocol(&mut self, src: impl ::protobuf::IntoProxied<::protobuf::Repeated<::protobuf::ProtoString>>) {
    unsafe {
      ::protobuf::__internal::runtime::message_set_repeated_field(
        ::protobuf::AsMut::as_mut(self).inner,
        0,
        src);
    }
  }

}  // impl TransportProtocolPreferences

impl ::std::ops::Drop for TransportProtocolPreferences {
  #[inline]
  fn drop(&mut self) {
  }
}

impl ::std::clone::Clone for TransportProtocolPreferences {
  fn clone(&self) -> Self {
    self.as_view().to_owned()
  }
}

impl ::protobuf::AsView for TransportProtocolPreferences {
  type Proxied = Self;
  fn as_view(&self) -> TransportProtocolPreferencesView<'_> {
    self.as_view()
  }
}

impl ::protobuf::AsMut for TransportProtocolPreferences {
  type MutProxied = Self;
  fn as_mut(&mut self) -> TransportProtocolPreferencesMut<'_> {
    self.as_mut()
  }
}

unsafe impl ::protobuf::__internal::runtime::AssociatedMiniTable for TransportProtocolPreferences {
  fn mini_table() -> ::protobuf::__internal::runtime::MiniTablePtr {
    static ONCE_LOCK: ::std::sync::OnceLock<::protobuf::__internal::runtime::MiniTableInitPtr> =
        ::std::sync::OnceLock::new();
    unsafe {
      ONCE_LOCK.get_or_init(|| {
        super::grpc_gcp_transport_security_common_proto::grpc__gcp__TransportProtocolPreferences_msg_init.0 =
            ::protobuf::__internal::runtime::build_mini_table("$ME");
        ::protobuf::__internal::runtime::link_mini_table(
            super::grpc_gcp_transport_security_common_proto::grpc__gcp__TransportProtocolPreferences_msg_init.0, &[], &[]);
        ::protobuf::__internal::runtime::MiniTableInitPtr(super::grpc_gcp_transport_security_common_proto::grpc__gcp__TransportProtocolPreferences_msg_init.0)
      }).0
    }
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetArena for TransportProtocolPreferences {
  fn get_arena(&mut self, _private: ::protobuf::__internal::Private) -> &::protobuf::__internal::runtime::Arena {
    self.inner.arena()
  }
}

unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtrMut for TransportProtocolPreferences {
  type Msg = TransportProtocolPreferences;
  fn get_ptr_mut(&mut self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<TransportProtocolPreferences> {
    self.inner.ptr_mut()
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtr for TransportProtocolPreferences {
  type Msg = TransportProtocolPreferences;
  fn get_ptr(&self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<TransportProtocolPreferences> {
    self.inner.ptr()
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtrMut for TransportProtocolPreferencesMut<'_> {
  type Msg = TransportProtocolPreferences;
  fn get_ptr_mut(&mut self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<TransportProtocolPreferences> {
    self.inner.ptr_mut()
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtr for TransportProtocolPreferencesMut<'_> {
  type Msg = TransportProtocolPreferences;
  fn get_ptr(&self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<TransportProtocolPreferences> {
    self.inner.ptr()
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtr for TransportProtocolPreferencesView<'_> {
  type Msg = TransportProtocolPreferences;
  fn get_ptr(&self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<TransportProtocolPreferences> {
    self.inner.ptr()
  }
}

unsafe impl ::protobuf::__internal::runtime::UpbGetArena for TransportProtocolPreferencesMut<'_> {
  fn get_arena(&mut self, _private: ::protobuf::__internal::Private) -> &::protobuf::__internal::runtime::Arena {
    self.inner.arena()
  }
}



// This variable must not be referenced except by protobuf generated
// code.
pub(crate) static mut grpc__gcp__NegotiatedTransportProtocol_msg_init: ::protobuf::__internal::runtime::MiniTableInitPtr =
    ::protobuf::__internal::runtime::MiniTableInitPtr(::protobuf::__internal::runtime::MiniTablePtr::dangling());
#[allow(non_camel_case_types)]
pub struct NegotiatedTransportProtocol {
  inner: ::protobuf::__internal::runtime::OwnedMessageInner<NegotiatedTransportProtocol>
}

impl ::protobuf::Message for NegotiatedTransportProtocol {
  type MessageView<'msg> = NegotiatedTransportProtocolView<'msg>;
  type MessageMut<'msg> = NegotiatedTransportProtocolMut<'msg>;
}

impl ::std::default::Default for NegotiatedTransportProtocol {
  fn default() -> Self {
    Self::new()
  }
}

impl ::std::fmt::Debug for NegotiatedTransportProtocol {
  fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
    write!(f, "{}", ::protobuf::__internal::runtime::debug_string(self))
  }
}

// SAFETY:
// - `NegotiatedTransportProtocol` is `Sync` because it does not implement interior mutability.
//    Neither does `NegotiatedTransportProtocolMut`.
unsafe impl ::std::marker::Sync for NegotiatedTransportProtocol {}

// SAFETY:
// - `NegotiatedTransportProtocol` is `Send` because it uniquely owns its arena and does
//   not use thread-local data.
unsafe impl ::std::marker::Send for NegotiatedTransportProtocol {}

impl ::protobuf::Proxied for NegotiatedTransportProtocol {
  type View<'msg> = NegotiatedTransportProtocolView<'msg>;
}

impl ::protobuf::__internal::SealedInternal for NegotiatedTransportProtocol {}

impl ::protobuf::MutProxied for NegotiatedTransportProtocol {
  type Mut<'msg> = NegotiatedTransportProtocolMut<'msg>;
}

#[derive(Copy, Clone)]
#[allow(dead_code)]
pub struct NegotiatedTransportProtocolView<'msg> {
  inner: ::protobuf::__internal::runtime::MessageViewInner<'msg, NegotiatedTransportProtocol>,
}

impl<'msg> ::protobuf::__internal::SealedInternal for NegotiatedTransportProtocolView<'msg> {}

impl<'msg> ::protobuf::MessageView<'msg> for NegotiatedTransportProtocolView<'msg> {
  type Message = NegotiatedTransportProtocol;
}

impl ::std::fmt::Debug for NegotiatedTransportProtocolView<'_> {
  fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
    write!(f, "{}", ::protobuf::__internal::runtime::debug_string(self))
  }
}

impl ::std::default::Default for NegotiatedTransportProtocolView<'_> {
  fn default() -> NegotiatedTransportProtocolView<'static> {
    ::protobuf::__internal::runtime::MessageViewInner::default().into()
  }
}

impl<'msg> From<::protobuf::__internal::runtime::MessageViewInner<'msg, NegotiatedTransportProtocol>> for NegotiatedTransportProtocolView<'msg> {
  fn from(inner: ::protobuf::__internal::runtime::MessageViewInner<'msg, NegotiatedTransportProtocol>) -> Self {
    Self { inner }
  }
}

#[allow(dead_code)]
impl<'msg> NegotiatedTransportProtocolView<'msg> {

  pub fn to_owned(&self) -> NegotiatedTransportProtocol {
    ::protobuf::IntoProxied::into_proxied(*self, ::protobuf::__internal::Private)
  }

  // transport_protocol: optional string
  pub fn transport_protocol(self) -> ::protobuf::View<'msg, ::protobuf::ProtoString> {
    let str_view = unsafe {
      self.inner.ptr().get_string_at_index(
        0, (b"").into()
      )
    };
    ::protobuf::ProtoStr::from_utf8_unchecked(unsafe { str_view.as_ref() })
  }

}

// SAFETY:
// - `NegotiatedTransportProtocolView` is `Sync` because it does not support mutation.
unsafe impl ::std::marker::Sync for NegotiatedTransportProtocolView<'_> {}

// SAFETY:
// - `NegotiatedTransportProtocolView` is `Send` because while its alive a `NegotiatedTransportProtocolMut` cannot.
// - `NegotiatedTransportProtocolView` does not use thread-local data.
unsafe impl ::std::marker::Send for NegotiatedTransportProtocolView<'_> {}

impl<'msg> ::protobuf::AsView for NegotiatedTransportProtocolView<'msg> {
  type Proxied = NegotiatedTransportProtocol;
  fn as_view(&self) -> ::protobuf::View<'msg, NegotiatedTransportProtocol> {
    *self
  }
}

impl<'msg> ::protobuf::IntoView<'msg> for NegotiatedTransportProtocolView<'msg> {
  fn into_view<'shorter>(self) -> NegotiatedTransportProtocolView<'shorter>
  where
      'msg: 'shorter {
    self
  }
}

impl<'msg> ::protobuf::IntoProxied<NegotiatedTransportProtocol> for NegotiatedTransportProtocolView<'msg> {
  fn into_proxied(self, _private: ::protobuf::__internal::Private) -> NegotiatedTransportProtocol {
    let mut dst = NegotiatedTransportProtocol::new();
    assert!(unsafe {
      dst.inner.ptr_mut().deep_copy(self.inner.ptr(), dst.inner.arena())
    });
    dst
  }
}

impl<'msg> ::protobuf::IntoProxied<NegotiatedTransportProtocol> for NegotiatedTransportProtocolMut<'msg> {
  fn into_proxied(self, _private: ::protobuf::__internal::Private) -> NegotiatedTransportProtocol {
    ::protobuf::IntoProxied::into_proxied(::protobuf::IntoView::into_view(self), _private)
  }
}

impl ::protobuf::__internal::EntityType for NegotiatedTransportProtocol {
    type Tag = ::protobuf::__internal::entity_tag::MessageTag;
}

impl<'msg> ::protobuf::__internal::EntityType for NegotiatedTransportProtocolView<'msg> {
    type Tag = ::protobuf::__internal::entity_tag::ViewProxyTag;
}

impl<'msg> ::protobuf::__internal::EntityType for NegotiatedTransportProtocolMut<'msg> {
    type Tag = ::protobuf::__internal::entity_tag::MutProxyTag;
}

#[allow(dead_code)]
#[allow(non_camel_case_types)]
pub struct NegotiatedTransportProtocolMut<'msg> {
  inner: ::protobuf::__internal::runtime::MessageMutInner<'msg, NegotiatedTransportProtocol>,
}

impl<'msg> ::protobuf::__internal::SealedInternal for NegotiatedTransportProtocolMut<'msg> {}

impl<'msg> ::protobuf::MessageMut<'msg> for NegotiatedTransportProtocolMut<'msg> {
  type Message = NegotiatedTransportProtocol;
}

impl ::std::fmt::Debug for NegotiatedTransportProtocolMut<'_> {
  fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
    write!(f, "{}", ::protobuf::__internal::runtime::debug_string(self))
  }
}

impl<'msg> From<::protobuf::__internal::runtime::MessageMutInner<'msg, NegotiatedTransportProtocol>> for NegotiatedTransportProtocolMut<'msg> {
  fn from(inner: ::protobuf::__internal::runtime::MessageMutInner<'msg, NegotiatedTransportProtocol>) -> Self {
    Self { inner }
  }
}

#[allow(dead_code)]
impl<'msg> NegotiatedTransportProtocolMut<'msg> {

  #[doc(hidden)]
  pub fn as_message_mut_inner(&mut self, _private: ::protobuf::__internal::Private)
    -> ::protobuf::__internal::runtime::MessageMutInner<'msg, NegotiatedTransportProtocol> {
    self.inner.reborrow()
  }

  pub fn to_owned(&self) -> NegotiatedTransportProtocol {
    ::protobuf::AsView::as_view(self).to_owned()
  }

  // transport_protocol: optional string
  pub fn transport_protocol(&self) -> ::protobuf::View<'_, ::protobuf::ProtoString> {
    let str_view = unsafe {
      self.inner.ptr().get_string_at_index(
        0, (b"").into()
      )
    };
    ::protobuf::ProtoStr::from_utf8_unchecked(unsafe { str_view.as_ref() })
  }
  pub fn set_transport_protocol(&mut self, val: impl ::protobuf::IntoProxied<::protobuf::ProtoString>) {
    unsafe {
      ::protobuf::__internal::runtime::message_set_string_field(
        ::protobuf::AsMut::as_mut(self).inner,
        0,
        val);
    }
  }

}

// SAFETY:
// - `NegotiatedTransportProtocolMut` does not perform any shared mutation.
unsafe impl ::std::marker::Send for NegotiatedTransportProtocolMut<'_> {}

// SAFETY:
// - `NegotiatedTransportProtocolMut` does not perform any shared mutation.
unsafe impl ::std::marker::Sync for NegotiatedTransportProtocolMut<'_> {}

impl<'msg> ::protobuf::AsView for NegotiatedTransportProtocolMut<'msg> {
  type Proxied = NegotiatedTransportProtocol;
  fn as_view(&self) -> ::protobuf::View<'_, NegotiatedTransportProtocol> {
    self.inner.as_view().into()
  }
}

impl<'msg> ::protobuf::IntoView<'msg> for NegotiatedTransportProtocolMut<'msg> {
  fn into_view<'shorter>(self) -> ::protobuf::View<'shorter, NegotiatedTransportProtocol>
  where
      'msg: 'shorter {
    self.inner.as_view().into()
  }
}

impl<'msg> ::protobuf::AsMut for NegotiatedTransportProtocolMut<'msg> {
  type MutProxied = NegotiatedTransportProtocol;
  fn as_mut(&mut self) -> NegotiatedTransportProtocolMut<'msg> {
    self.inner.reborrow().into()
  }
}

impl<'msg> ::protobuf::IntoMut<'msg> for NegotiatedTransportProtocolMut<'msg> {
  fn into_mut<'shorter>(self) -> NegotiatedTransportProtocolMut<'shorter>
  where
      'msg: 'shorter {
    self
  }
}

#[allow(dead_code)]
impl NegotiatedTransportProtocol {
  pub fn new() -> Self {
    Self { inner: ::protobuf::__internal::runtime::OwnedMessageInner::<Self>::new() }
  }


  #[doc(hidden)]
  pub fn as_message_mut_inner(&mut self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessageMutInner<'_, NegotiatedTransportProtocol> {
    ::protobuf::__internal::runtime::MessageMutInner::mut_of_owned(&mut self.inner)
  }

  pub fn as_view(&self) -> NegotiatedTransportProtocolView<'_> {
    ::protobuf::__internal::runtime::MessageViewInner::view_of_owned(&self.inner).into()
  }

  pub fn as_mut(&mut self) -> NegotiatedTransportProtocolMut<'_> {
    ::protobuf::__internal::runtime::MessageMutInner::mut_of_owned(&mut self.inner).into()
  }

  // transport_protocol: optional string
  pub fn transport_protocol(&self) -> ::protobuf::View<'_, ::protobuf::ProtoString> {
    let str_view = unsafe {
      self.inner.ptr().get_string_at_index(
        0, (b"").into()
      )
    };
    ::protobuf::ProtoStr::from_utf8_unchecked(unsafe { str_view.as_ref() })
  }
  pub fn set_transport_protocol(&mut self, val: impl ::protobuf::IntoProxied<::protobuf::ProtoString>) {
    unsafe {
      ::protobuf::__internal::runtime::message_set_string_field(
        ::protobuf::AsMut::as_mut(self).inner,
        0,
        val);
    }
  }

}  // impl NegotiatedTransportProtocol

impl ::std::ops::Drop for NegotiatedTransportProtocol {
  #[inline]
  fn drop(&mut self) {
  }
}

impl ::std::clone::Clone for NegotiatedTransportProtocol {
  fn clone(&self) -> Self {
    self.as_view().to_owned()
  }
}

impl ::protobuf::AsView for NegotiatedTransportProtocol {
  type Proxied = Self;
  fn as_view(&self) -> NegotiatedTransportProtocolView<'_> {
    self.as_view()
  }
}

impl ::protobuf::AsMut for NegotiatedTransportProtocol {
  type MutProxied = Self;
  fn as_mut(&mut self) -> NegotiatedTransportProtocolMut<'_> {
    self.as_mut()
  }
}

unsafe impl ::protobuf::__internal::runtime::AssociatedMiniTable for NegotiatedTransportProtocol {
  fn mini_table() -> ::protobuf::__internal::runtime::MiniTablePtr {
    static ONCE_LOCK: ::std::sync::OnceLock<::protobuf::__internal::runtime::MiniTableInitPtr> =
        ::std::sync::OnceLock::new();
    unsafe {
      ONCE_LOCK.get_or_init(|| {
        super::grpc_gcp_transport_security_common_proto::grpc__gcp__NegotiatedTransportProtocol_msg_init.0 =
            ::protobuf::__internal::runtime::build_mini_table("$M1P");
        ::protobuf::__internal::runtime::link_mini_table(
            super::grpc_gcp_transport_security_common_proto::grpc__gcp__NegotiatedTransportProtocol_msg_init.0, &[], &[]);
        ::protobuf::__internal::runtime::MiniTableInitPtr(super::grpc_gcp_transport_security_common_proto::grpc__gcp__NegotiatedTransportProtocol_msg_init.0)
      }).0
    }
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetArena for NegotiatedTransportProtocol {
  fn get_arena(&mut self, _private: ::protobuf::__internal::Private) -> &::protobuf::__internal::runtime::Arena {
    self.inner.arena()
  }
}

unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtrMut for NegotiatedTransportProtocol {
  type Msg = NegotiatedTransportProtocol;
  fn get_ptr_mut(&mut self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<NegotiatedTransportProtocol> {
    self.inner.ptr_mut()
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtr for NegotiatedTransportProtocol {
  type Msg = NegotiatedTransportProtocol;
  fn get_ptr(&self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<NegotiatedTransportProtocol> {
    self.inner.ptr()
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtrMut for NegotiatedTransportProtocolMut<'_> {
  type Msg = NegotiatedTransportProtocol;
  fn get_ptr_mut(&mut self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<NegotiatedTransportProtocol> {
    self.inner.ptr_mut()
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtr for NegotiatedTransportProtocolMut<'_> {
  type Msg = NegotiatedTransportProtocol;
  fn get_ptr(&self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<NegotiatedTransportProtocol> {
    self.inner.ptr()
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtr for NegotiatedTransportProtocolView<'_> {
  type Msg = NegotiatedTransportProtocol;
  fn get_ptr(&self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<NegotiatedTransportProtocol> {
    self.inner.ptr()
  }
}

unsafe impl ::protobuf::__internal::runtime::UpbGetArena for NegotiatedTransportProtocolMut<'_> {
  fn get_arena(&mut self, _private: ::protobuf::__internal::Private) -> &::protobuf::__internal::runtime::Arena {
    self.inner.arena()
  }
}



#[repr(transparent)]
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SecurityLevel(i32);

#[allow(non_upper_case_globals)]
impl SecurityLevel {
  pub const SecurityNone: SecurityLevel = SecurityLevel(0);
  pub const IntegrityOnly: SecurityLevel = SecurityLevel(1);
  pub const IntegrityAndPrivacy: SecurityLevel = SecurityLevel(2);

  fn constant_name(&self) -> ::std::option::Option<&'static str> {
    #[allow(unreachable_patterns)] // In the case of aliases, just emit them all and let the first one match.
    Some(match self.0 {
      0 => "SecurityNone",
      1 => "IntegrityOnly",
      2 => "IntegrityAndPrivacy",
      _ => return None
    })
  }
}

impl ::std::convert::From<SecurityLevel> for i32 {
  fn from(val: SecurityLevel) -> i32 {
    val.0
  }
}

impl ::std::convert::From<i32> for SecurityLevel {
  fn from(val: i32) -> SecurityLevel {
    Self(val)
  }
}

impl ::std::default::Default for SecurityLevel {
  fn default() -> Self {
    Self(0)
  }
}

impl ::std::fmt::Debug for SecurityLevel {
  fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
    if let Some(constant_name) = self.constant_name() {
      write!(f, "SecurityLevel::{}", constant_name)
    } else {
      write!(f, "SecurityLevel::from({})", self.0)
    }
  }
}

impl ::protobuf::IntoProxied<i32> for SecurityLevel {
  fn into_proxied(self, _: ::protobuf::__internal::Private) -> i32 {
    self.0
  }
}

impl ::protobuf::__internal::SealedInternal for SecurityLevel {}

impl ::protobuf::Proxied for SecurityLevel {
  type View<'a> = SecurityLevel;
}

impl ::protobuf::AsView for SecurityLevel {
  type Proxied = SecurityLevel;

  fn as_view(&self) -> SecurityLevel {
    *self
  }
}

impl<'msg> ::protobuf::IntoView<'msg> for SecurityLevel {
  fn into_view<'shorter>(self) -> SecurityLevel where 'msg: 'shorter {
    self
  }
}

// SAFETY: this is an enum type
unsafe impl ::protobuf::__internal::Enum for SecurityLevel {
  const NAME: &'static str = "SecurityLevel";

  fn is_known(value: i32) -> bool {
    matches!(value, 0|1|2)
  }
}

impl ::protobuf::__internal::EntityType for SecurityLevel {
    type Tag = ::protobuf::__internal::entity_tag::EnumTag;
}


