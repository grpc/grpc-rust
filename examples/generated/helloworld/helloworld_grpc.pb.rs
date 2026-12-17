/// Generated client implementations.
pub mod greeter_client {
    #![allow(unused_imports, dead_code, missing_docs, clippy::wildcard_imports)]
    use grpc::client::*;
    use grpc_protobuf::*;
    use grpc_protobuf::client::*;
    /// The greeting service definition.
    #[derive(Debug, Clone)]
    pub struct GreeterClient<T> {
        channel: T,
    }
    impl<T> GreeterClient<T>
    where
        T: grpc::client::Invoke,
    {
        pub fn new(channel: T) -> Self {
            Self { channel }
        }
        /// Sends a greeting
        pub fn say_hello<ReqMsgView>(
            &self,
            request: ReqMsgView,
        ) -> UnaryCallBuilder<'_, &T, ReqMsgView, super::HelloReply>
        where
            ReqMsgView: protobuf::AsView<Proxied = super::HelloRequest> + Send + Sync,
        {
            UnaryCallBuilder::new(&self.channel, "/helloworld.Greeter/SayHello", request)
        }
    }
}
/// Generated server implementations.
pub mod greeter_server {
    #![allow(unused_variables, dead_code, missing_docs, clippy::wildcard_imports)]
    mod method_wrappers {
        pub(super) struct SayHello<T> {
            pub(super) service: std::sync::Arc<T>,
        }
        impl<T: super::Greeter> grpc_protobuf::server::UnaryMethod for SayHello<T> {
            type Request = super::super::HelloRequest;
            type Response = super::super::HelloReply;
            async fn call(
                &self,
                request: <Self::Request as protobuf::Proxied>::View<'_>,
                response: <Self::Response as protobuf::MutProxied>::Mut<'_>,
            ) -> grpc_protobuf::ServerStatus {
                self.service.say_hello(request, response).await
            }
        }
    }
    /// Generated trait containing gRPC methods that should be implemented for use with GreeterServer.
    #[grpc::async_trait]
    pub trait Greeter: std::marker::Send + std::marker::Sync + 'static {
        /// Sends a greeting
        async fn say_hello(
            &self,
            request: super::HelloRequestView<'_>,
            response: super::HelloReplyMut<'_>,
        ) -> grpc_protobuf::ServerStatus {
            Err(
                grpc_protobuf::ServerStatusError::new(
                    grpc_protobuf::StatusCodeError::Unimplemented,
                    "Not yet implemented",
                ),
            )
        }
    }
    /// The greeting service definition.
    #[derive(Debug)]
    pub struct GreeterServer<T> {
        inner: std::sync::Arc<T>,
    }
    impl<T> GreeterServer<T> {
        pub fn new(inner: T) -> Self {
            Self::from_arc(std::sync::Arc::new(inner))
        }
        pub fn from_arc(inner: std::sync::Arc<T>) -> Self {
            Self { inner }
        }
    }
    impl<T: Greeter> grpc::server::service::Service for GreeterServer<T> {
        fn descriptor(&self) -> grpc::server::descriptor::ServiceDescriptor {
            grpc::server::descriptor::ServiceDescriptor::new(
                "helloworld.Greeter",
                vec![
                    grpc::server::descriptor::MethodDescriptor::new("/helloworld.Greeter/SayHello"),
                ],
            )
        }
        fn register_methods(
            self,
        ) -> std::vec::Vec<
            (std::string::String, grpc::server::boxed::ArcHandler),
        > {
            vec![
                ("/helloworld.Greeter/SayHello".to_string(),
                grpc::server::boxed::ArcHandler::new(grpc_protobuf::server::UnaryAdapter::new(method_wrappers::SayHello
                { service : self.inner.clone(), })),),
            ]
        }
    }
}
