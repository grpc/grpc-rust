/*
 *
 * Copyright 2025 gRPC authors.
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

use std::ffi::OsString;
use std::net::Ipv6Addr;
use std::net::SocketAddr;
use std::str::FromStr;
use std::sync::Arc;

use grpc::credentials::LocalServerCredentials;
use grpc::credentials::ServerCredentials;
use grpc::server::Http2Listener;
use grpc::server::Server as GrpcServer;
use grpc_rustls::Identity as GrpcIdentity;
use grpc_rustls::StaticProvider;
use grpc_rustls::server::RustlsServerCredentials;
use grpc_rustls::server::ServerTlsConfig as GrpcServerTlsConfig;
use interop::server_prost;
use interop::server_protobuf;
use tonic::transport::Identity as TonicIdentity;
use tonic::transport::Server as TonicServer;
use tonic::transport::ServerTlsConfig as TonicServerTlsConfig;

#[derive(Debug)]
struct Opts {
    port: u16,
    use_tls: bool,
    codec: Codec,
}

#[derive(Debug)]
enum Codec {
    Prost,
    Protobuf,
}

impl FromStr for Codec {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "prost" => Ok(Codec::Prost),
            "protobuf" => Ok(Codec::Protobuf),
            _ => Err(format!("Invalid codec: {}", s)),
        }
    }
}

impl Opts {
    fn parse() -> Result<Self, pico_args::Error> {
        // interop/test.sh passes `--use_tls` bare; gRPC's interop harness
        // passes it with a value (`--use_tls=true`).
        let args: Vec<OsString> = std::env::args_os()
            .skip(1)
            .map(|arg| match arg.to_str() {
                Some("--use_tls") => OsString::from("--use_tls=true"),
                _ => arg,
            })
            .collect();
        let mut pargs = pico_args::Arguments::from_vec(args);
        Ok(Self {
            port: pargs.opt_value_from_str("--port")?.unwrap_or(10000),
            use_tls: pargs.opt_value_from_str("--use_tls")?.unwrap_or(false),
            codec: pargs.value_from_str("--codec")?,
        })
    }
}

#[tokio::main]
async fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    interop::trace_init();

    let matches = Opts::parse()?;

    let addr = SocketAddr::from((Ipv6Addr::UNSPECIFIED, matches.port));

    match matches.codec {
        Codec::Prost => {
            let mut builder = TonicServer::builder();

            if matches.use_tls {
                let cert = std::fs::read_to_string("interop/data/server1.pem")?;
                let key = std::fs::read_to_string("interop/data/server1.key")?;
                let identity = TonicIdentity::from_pem(cert, key);

                builder = builder.tls_config(TonicServerTlsConfig::new().identity(identity))?;
            }

            let test_service =
                server_prost::TestServiceServer::new(server_prost::TestService::default());
            let unimplemented_service = server_prost::UnimplementedServiceServer::new(
                server_prost::UnimplementedService::default(),
            );

            // Wrap this test_service with a service that will echo headers as trailers.
            let test_service_svc = server_prost::EchoHeadersSvc::new(test_service);

            builder
                .add_service(test_service_svc)
                .add_service(unimplemented_service)
                .serve(addr)
                .await?;
        }
        Codec::Protobuf => {
            let test_service = server_protobuf::TestServiceServer::new(
                server_protobuf::InteropTestService::default(),
            );

            let server = GrpcServer::builder()
                .with_interceptor(server_protobuf::EchoHeaders::new())
                .add_service(test_service)
                .build();

            let creds: Arc<dyn ServerCredentials> = if matches.use_tls {
                let crypto_provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
                let cert = std::fs::read("interop/data/server1.pem")?;
                let key = std::fs::read("interop/data/server1.key")?;
                let identity = GrpcIdentity::from_pem(cert, key);
                let identity_provider = StaticProvider::new(vec![identity]);
                let tls_config = GrpcServerTlsConfig::new(crypto_provider, identity_provider);
                Arc::new(RustlsServerCredentials::new(tls_config)?)
            } else {
                Arc::new(LocalServerCredentials::new())
            };

            let socket = std::net::TcpListener::bind(addr)?;
            let listener = Http2Listener::tcp(socket, creds, grpc_tokio::runtime())?.build();
            server.serve(listener).await?;
        }
    };

    Ok(())
}
