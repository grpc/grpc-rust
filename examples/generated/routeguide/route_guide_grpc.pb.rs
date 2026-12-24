/// Generated client implementations.
pub mod route_guide_client {
    #![allow(dead_code, missing_docs)]
    /// Interface exported by the server.
    #[derive(::std::fmt::Debug, ::std::clone::Clone)]
    pub struct RouteGuideClient<T> {
        channel: T,
    }
    impl<T> RouteGuideClient<T>
    where
        T: ::grpc::client::Invoke,
    {
        pub fn new(channel: T) -> Self {
            Self { channel }
        }
        /// A simple RPC.
        ///
        /// Obtains the feature at a given position.
        ///
        /// A feature with an empty name is returned if there's no feature at the given
        /// position.
        pub fn get_feature<ReqMsgView>(
            &self,
            request: ReqMsgView,
        ) -> ::grpc_protobuf::client::UnaryCallBuilder<
            '_,
            &T,
            ReqMsgView,
            super::Feature,
        >
        where
            ReqMsgView: ::protobuf::AsView<Proxied = super::Point> + ::std::marker::Send
                + ::std::marker::Sync,
        {
            ::grpc_protobuf::client::UnaryCallBuilder::new(
                &self.channel,
                "/routeguide.RouteGuide/GetFeature",
                request,
            )
        }
        /// A server-to-client streaming RPC.
        ///
        /// Obtains the Features available within the given Rectangle.  Results are
        /// streamed rather than returned at once (e.g. in a response message with a
        /// repeated field), as the rectangle may cover a large area and contain a
        /// huge number of features.
        pub fn list_features<ReqMsgView>(
            &self,
            request: ReqMsgView,
        ) -> ::grpc_protobuf::client::ServerStreamingCallBuilder<
            '_,
            &T,
            ReqMsgView,
            super::Feature,
        >
        where
            ReqMsgView: ::protobuf::AsView<Proxied = super::Rectangle>
                + ::std::marker::Send + ::std::marker::Sync,
        {
            ::grpc_protobuf::client::ServerStreamingCallBuilder::new(
                &self.channel,
                "/routeguide.RouteGuide/ListFeatures",
                request,
            )
        }
        /// A client-to-server streaming RPC.
        ///
        /// Accepts a stream of Points on a route being traversed, returning a
        /// RouteSummary when traversal is completed.
        pub fn record_route(
            &self,
        ) -> ::grpc_protobuf::client::ClientStreamingCallBuilder<
            '_,
            &T,
            super::Point,
            super::RouteSummary,
        > {
            ::grpc_protobuf::client::ClientStreamingCallBuilder::new(
                &self.channel,
                "/routeguide.RouteGuide/RecordRoute",
            )
        }
        /// A Bidirectional streaming RPC.
        ///
        /// Accepts a stream of RouteNotes sent while a route is being traversed,
        /// while receiving other RouteNotes (e.g. from other users).
        pub fn route_chat(
            &self,
        ) -> ::grpc_protobuf::client::BidiCallBuilder<
            '_,
            &T,
            super::RouteNote,
            super::RouteNote,
        > {
            ::grpc_protobuf::client::BidiCallBuilder::new(
                &self.channel,
                "/routeguide.RouteGuide/RouteChat",
            )
        }
    }
}
/// Generated server implementations.
pub mod route_guide_server {
    #![allow(unused_variables, dead_code, missing_docs)]
    mod method_wrappers {
        pub(super) struct GetFeatureMethod<T> {
            pub(super) service: ::std::sync::Arc<T>,
        }
        impl<T: super::RouteGuide> ::grpc_protobuf::server::UnaryMethod
        for GetFeatureMethod<T> {
            type Request = super::super::Point;
            type Response = super::super::Feature;
            async fn call(
                &self,
                request: <Self::Request as ::protobuf::Proxied>::View<'_>,
                response: <Self::Response as ::protobuf::MutProxied>::Mut<'_>,
            ) -> ::grpc_protobuf::ServerStatus {
                <T as super::RouteGuide>::get_feature(&self.service, request, response)
                    .await
            }
        }
        pub(super) struct ListFeaturesMethod<T> {
            pub(super) service: ::std::sync::Arc<T>,
        }
        impl<T: super::RouteGuide> ::grpc_protobuf::server::ServerStreamingMethod
        for ListFeaturesMethod<T> {
            type Request = super::super::Rectangle;
            type Response = super::super::Feature;
            async fn call(
                &self,
                request: <Self::Request as ::protobuf::Proxied>::View<'_>,
                responses: ::grpc_protobuf::server::GrpcStreamingResponse<
                    '_,
                    super::super::Feature,
                >,
            ) -> ::grpc_protobuf::ServerStatus {
                <T as super::RouteGuide>::list_features(
                        &self.service,
                        request,
                        responses,
                    )
                    .await
            }
        }
        pub(super) struct RecordRouteMethod<T> {
            pub(super) service: ::std::sync::Arc<T>,
        }
        impl<T: super::RouteGuide> ::grpc_protobuf::server::ClientStreamingMethod
        for RecordRouteMethod<T> {
            type Request = super::super::Point;
            type Response = super::super::RouteSummary;
            async fn call(
                &self,
                requests: ::grpc_protobuf::server::GrpcStreamingRequest<
                    super::super::Point,
                >,
                response: <Self::Response as ::protobuf::MutProxied>::Mut<'_>,
            ) -> ::grpc_protobuf::ServerStatus {
                <T as super::RouteGuide>::record_route(&self.service, requests, response)
                    .await
            }
        }
        pub(super) struct RouteChatMethod<T> {
            pub(super) service: ::std::sync::Arc<T>,
        }
        impl<T: super::RouteGuide> ::grpc_protobuf::server::BidiStreamingMethod
        for RouteChatMethod<T> {
            type Request = super::super::RouteNote;
            type Response = super::super::RouteNote;
            async fn call(
                &self,
                requests: ::grpc_protobuf::server::GrpcStreamingRequest<
                    super::super::RouteNote,
                >,
                responses: ::grpc_protobuf::server::GrpcStreamingResponse<
                    '_,
                    super::super::RouteNote,
                >,
            ) -> ::grpc_protobuf::ServerStatus {
                <T as super::RouteGuide>::route_chat(&self.service, requests, responses)
                    .await
            }
        }
    }
    /// Generated trait containing gRPC methods that should be implemented for use with RouteGuideServer.
    #[::grpc::async_trait]
    pub trait RouteGuide: ::std::marker::Send + ::std::marker::Sync + 'static {
        /// A simple RPC.
        ///
        /// Obtains the feature at a given position.
        ///
        /// A feature with an empty name is returned if there's no feature at the given
        /// position.
        async fn get_feature(
            &self,
            request: super::PointView<'_>,
            response: super::FeatureMut<'_>,
        ) -> ::grpc_protobuf::ServerStatus {
            ::std::result::Result::Err(
                ::grpc_protobuf::ServerStatusError::new(
                    ::grpc_protobuf::StatusCodeError::Unimplemented,
                    "Not yet implemented",
                ),
            )
        }
        /// A server-to-client streaming RPC.
        ///
        /// Obtains the Features available within the given Rectangle.  Results are
        /// streamed rather than returned at once (e.g. in a response message with a
        /// repeated field), as the rectangle may cover a large area and contain a
        /// huge number of features.
        async fn list_features(
            &self,
            request: super::RectangleView<'_>,
            responses: ::grpc_protobuf::server::GrpcStreamingResponse<'_, super::Feature>,
        ) -> ::grpc_protobuf::ServerStatus {
            ::std::result::Result::Err(
                ::grpc_protobuf::ServerStatusError::new(
                    ::grpc_protobuf::StatusCodeError::Unimplemented,
                    "Not yet implemented",
                ),
            )
        }
        /// A client-to-server streaming RPC.
        ///
        /// Accepts a stream of Points on a route being traversed, returning a
        /// RouteSummary when traversal is completed.
        async fn record_route(
            &self,
            request: ::grpc_protobuf::server::GrpcStreamingRequest<super::Point>,
            response: super::RouteSummaryMut<'_>,
        ) -> ::grpc_protobuf::ServerStatus {
            ::std::result::Result::Err(
                ::grpc_protobuf::ServerStatusError::new(
                    ::grpc_protobuf::StatusCodeError::Unimplemented,
                    "Not yet implemented",
                ),
            )
        }
        /// A Bidirectional streaming RPC.
        ///
        /// Accepts a stream of RouteNotes sent while a route is being traversed,
        /// while receiving other RouteNotes (e.g. from other users).
        async fn route_chat(
            &self,
            request: ::grpc_protobuf::server::GrpcStreamingRequest<super::RouteNote>,
            responses: ::grpc_protobuf::server::GrpcStreamingResponse<
                '_,
                super::RouteNote,
            >,
        ) -> ::grpc_protobuf::ServerStatus {
            ::std::result::Result::Err(
                ::grpc_protobuf::ServerStatusError::new(
                    ::grpc_protobuf::StatusCodeError::Unimplemented,
                    "Not yet implemented",
                ),
            )
        }
    }
    /// Interface exported by the server.
    #[derive(::std::fmt::Debug)]
    pub struct RouteGuideServer<T> {
        inner: ::std::sync::Arc<T>,
    }
    impl<T> RouteGuideServer<T> {
        pub fn new(inner: T) -> Self {
            Self::from_arc(::std::sync::Arc::new(inner))
        }
        pub fn from_arc(inner: ::std::sync::Arc<T>) -> Self {
            Self { inner }
        }
    }
    impl<T: self::RouteGuide> ::grpc::server::service::Service for RouteGuideServer<T> {
        fn descriptor(&self) -> ::grpc::server::descriptor::ServiceDescriptor {
            ::grpc::server::descriptor::ServiceDescriptor::new(
                "routeguide.RouteGuide",
                ::std::vec![
                    ::grpc::server::descriptor::MethodDescriptor::new("/routeguide.RouteGuide/GetFeature"),
                    ::grpc::server::descriptor::MethodDescriptor::new("/routeguide.RouteGuide/ListFeatures"),
                    ::grpc::server::descriptor::MethodDescriptor::new("/routeguide.RouteGuide/RecordRoute"),
                    ::grpc::server::descriptor::MethodDescriptor::new("/routeguide.RouteGuide/RouteChat"),
                ],
            )
        }
        fn register_methods(
            self,
        ) -> ::std::vec::Vec<
            (::std::string::String, ::grpc::server::boxed::ArcHandler),
        > {
            ::std::vec![
                (::std::string::String::from("/routeguide.RouteGuide/GetFeature"),
                ::grpc::server::boxed::ArcHandler::new(::grpc_protobuf::server::UnaryAdapter::new(method_wrappers::GetFeatureMethod
                { service : ::std::sync::Arc::clone(& self.inner), })),),
                (::std::string::String::from("/routeguide.RouteGuide/ListFeatures"),
                ::grpc::server::boxed::ArcHandler::new(::grpc_protobuf::server::ServerStreamingAdapter::new(method_wrappers::ListFeaturesMethod
                { service : ::std::sync::Arc::clone(& self.inner), })),),
                (::std::string::String::from("/routeguide.RouteGuide/RecordRoute"),
                ::grpc::server::boxed::ArcHandler::new(::grpc_protobuf::server::ClientStreamingAdapter::new(method_wrappers::RecordRouteMethod
                { service : ::std::sync::Arc::clone(& self.inner), })),),
                (::std::string::String::from("/routeguide.RouteGuide/RouteChat"),
                ::grpc::server::boxed::ArcHandler::new(::grpc_protobuf::server::BidiStreamingAdapter::new(method_wrappers::RouteChatMethod
                { service : ::std::sync::Arc::clone(& self.inner), })),),
            ]
        }
    }
}
