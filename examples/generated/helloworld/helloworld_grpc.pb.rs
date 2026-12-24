/// Generated client implementations.
pub mod greeter_client {
    #![allow(dead_code, missing_docs)]
    /// The greeting service definition.
    #[derive(::std::fmt::Debug, ::std::clone::Clone)]
    pub struct GreeterClient<T> {
        channel: T,
    }
    impl<T> GreeterClient<T>
    where
        T: ::grpc::client::Invoke,
    {
        pub fn new(channel: T) -> Self {
            Self { channel }
        }
        /// Sends a greeting
        pub fn say_hello<ReqMsgView>(
            &self,
            request: ReqMsgView,
        ) -> ::grpc_protobuf::client::UnaryCallBuilder<
            '_,
            &T,
            ReqMsgView,
            super::HelloReply,
        >
        where
            ReqMsgView: ::protobuf::AsView<Proxied = super::HelloRequest>
                + ::std::marker::Send + ::std::marker::Sync,
        {
            ::grpc_protobuf::client::UnaryCallBuilder::new(
                &self.channel,
                "/helloworld.Greeter/SayHello",
                request,
            )
        }
    }
}
/// Generated server implementations.
pub mod greeter_server {
    #![allow(unused_variables, dead_code, missing_docs)]
    mod method_wrappers {
        pub(super) struct SayHelloMethod<T> {
            pub(super) service: ::std::sync::Arc<T>,
        }
        impl<T: super::Greeter> ::grpc_protobuf::server::UnaryMethod
        for SayHelloMethod<T> {
            type Request = super::super::HelloRequest;
            type Response = super::super::HelloReply;
            async fn call(
                &self,
                request: <Self::Request as ::protobuf::Proxied>::View<'_>,
                response: <Self::Response as ::protobuf::MutProxied>::Mut<'_>,
            ) -> ::grpc_protobuf::ServerStatus {
                <T as super::Greeter>::say_hello(&self.service, request, response).await
            }
        }
    }
    /// Generated trait containing gRPC methods that should be implemented for use with GreeterServer.
    #[::grpc::async_trait]
    pub trait Greeter: ::std::marker::Send + ::std::marker::Sync + 'static {
        /// Sends a greeting
        async fn say_hello(
            &self,
            request: super::HelloRequestView<'_>,
            response: super::HelloReplyMut<'_>,
        ) -> ::grpc_protobuf::ServerStatus {
            ::std::result::Result::Err(
                ::grpc_protobuf::ServerStatusError::new(
                    ::grpc_protobuf::StatusCodeError::Unimplemented,
                    "Not yet implemented",
                ),
            )
        }
    }
    /// The greeting service definition.
    #[derive(::std::fmt::Debug)]
    pub struct GreeterServer<T> {
        inner: ::std::sync::Arc<T>,
    }
    impl<T> GreeterServer<T> {
        pub fn new(inner: T) -> Self {
            Self::from_arc(::std::sync::Arc::new(inner))
        }
        pub fn from_arc(inner: ::std::sync::Arc<T>) -> Self {
            Self { inner }
        }
    }
    impl<T: self::Greeter> ::grpc::server::service::Service for GreeterServer<T> {
        fn descriptor(&self) -> ::grpc::server::descriptor::ServiceDescriptor {
            ::grpc::server::descriptor::ServiceDescriptor::new(
                "helloworld.Greeter",
                ::std::vec![
                    ::grpc::server::descriptor::MethodDescriptor::new("/helloworld.Greeter/SayHello"),
                ],
            )
        }
        fn register_methods(
            self,
        ) -> ::std::vec::Vec<
            (::std::string::String, ::grpc::server::boxed::ArcHandler),
        > {
            ::std::vec![
                (::std::string::String::from("/helloworld.Greeter/SayHello"),
                ::grpc::server::boxed::ArcHandler::new(::grpc_protobuf::server::UnaryAdapter::new(method_wrappers::SayHelloMethod
                { service : ::std::sync::Arc::clone(& self.inner), })),),
            ]
        }
    }
}
