/// Generated client implementations.
pub mod handshaker_service_client {
    #![allow(
        dead_code,
        missing_docs,
    )]
    #[derive(::std::fmt::Debug, ::std::clone::Clone)]
    pub struct HandshakerServiceClient<T> {
        channel: T,
    }

    impl<T> HandshakerServiceClient<T>
    where
        T: ::grpc::client::Invoke,
    {
        pub fn new(channel: T) -> Self {
            Self { channel }
        }

        /// Handshaker service accepts a stream of handshaker request, returning a
        /// stream of handshaker response. Client is expected to send exactly one
        /// message with either client\_start or server\_start followed by one or more
        /// messages with next. Each time client sends a request, the handshaker
        /// service expects to respond. Client does not have to wait for service's
        /// response before sending next request.
        pub fn do_handshake(&self) -> ::grpc_protobuf::client::BidiCallBuilder<'_, &T, super::HandshakerReq, super::HandshakerResp> {
          ::grpc_protobuf::client::BidiCallBuilder::new(&self.channel, "/grpc.gcp.HandshakerService/DoHandshake")
        }
    }
}

/// Generated server implementations.
pub mod handshaker_service_server {
    #![allow(
        unused_variables,
        dead_code,
        missing_docs,
    )]

    mod method_wrappers {
        pub(super) struct DoHandshakeMethod<T> { pub(super) service: ::std::sync::Arc<T> }
        impl<T: super::HandshakerService> ::grpc_protobuf::server::BidiStreamingMethod for DoHandshakeMethod<T> {
            type Request = super::super::HandshakerReq;
            type Response = super::super::HandshakerResp;

            async fn call(
                &self,
                requests: ::grpc_protobuf::server::GrpcStreamingRequest<super::super::HandshakerReq>,
                responses: ::grpc_protobuf::server::GrpcStreamingResponse<'_, super::super::HandshakerResp>,
            ) -> ::grpc_protobuf::ServerStatus {
                <T as super::HandshakerService>::do_handshake(&self.service, requests, responses).await
            }
        }
    }

    /// Generated trait containing gRPC methods that should be implemented for use with HandshakerServiceServer.

    #[::grpc::async_trait]
    pub trait HandshakerService : ::std::marker::Send + ::std::marker::Sync + 'static {
        /// Handshaker service accepts a stream of handshaker request, returning a
/// stream of handshaker response. Client is expected to send exactly one
/// message with either client\_start or server\_start followed by one or more
/// messages with next. Each time client sends a request, the handshaker
/// service expects to respond. Client does not have to wait for service's
/// response before sending next request.

        async fn do_handshake(
            &self, 
            request: ::grpc_protobuf::server::GrpcStreamingRequest<super::HandshakerReq>,
            responses: ::grpc_protobuf::server::GrpcStreamingResponse<'_, super::HandshakerResp>,
        ) -> ::grpc_protobuf::ServerStatus {
            ::std::result::Result::Err(::grpc_protobuf::ServerStatusError::new(::grpc_protobuf::StatusCodeError::Unimplemented, "Not yet implemented"))
        }
    }

    #[derive(::std::fmt::Debug)]
    pub struct HandshakerServiceServer<T> {
        inner: ::std::sync::Arc<T>,
    }

    impl<T> HandshakerServiceServer<T> {
        pub fn new(inner: T) -> Self {
            Self::from_arc(::std::sync::Arc::new(inner))
        }

        pub fn from_arc(inner: ::std::sync::Arc<T>) -> Self {
            Self {
                inner,
            }
        }
    }

    impl<T: self::HandshakerService> ::grpc::server::service::Service for HandshakerServiceServer<T> {
        fn descriptor(&self) -> ::grpc::server::descriptor::ServiceDescriptor {
            ::grpc::server::descriptor::ServiceDescriptor::new(
                "grpc.gcp.HandshakerService",
                ::std::vec![
    ::grpc::server::descriptor::MethodDescriptor::new("/grpc.gcp.HandshakerService/DoHandshake"),
    ]
    )
    }

    fn register_methods(self) -> ::std::vec::Vec<(::std::string::String, ::grpc::server::boxed::ArcHandler)> {
    ::std::vec![
    (
        ::std::string::String::from("/grpc.gcp.HandshakerService/DoHandshake"),
        ::grpc::server::boxed::ArcHandler::new(::grpc_protobuf::server::BidiStreamingAdapter::new(method_wrappers::DoHandshakeMethod {
            service: ::std::sync::Arc::clone(&self.inner),
        })),
    ),
    ]
    }
    }
}
