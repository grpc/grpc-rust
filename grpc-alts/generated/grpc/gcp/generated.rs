#[path="altscontext.u.pb.rs"]
#[allow(nonstandard_style, unused)]
pub mod grpc_gcp_altscontext_proto;
#[allow(nonstandard_style, unused)]
#[doc(inline)]
pub use grpc_gcp_altscontext_proto::*;
#[path="handshaker.u.pb.rs"]
#[allow(nonstandard_style, unused)]
pub mod grpc_gcp_handshaker_proto;
#[allow(nonstandard_style, unused)]
#[doc(inline)]
pub use grpc_gcp_handshaker_proto::*;
#[path="transport_security_common.u.pb.rs"]
#[allow(nonstandard_style, unused)]
pub mod grpc_gcp_transport_security_common_proto;
#[allow(nonstandard_style, unused)]
#[doc(inline)]
pub use grpc_gcp_transport_security_common_proto::*;
#[allow(nonstandard_style, unused)]
pub mod __unstable {
pub static GRPC_GCP_ALTSCONTEXT_DESCRIPTOR_INFO: ::protobuf::__internal::runtime::__unstable::DescriptorInfo = ::protobuf::__internal::runtime::__unstable::DescriptorInfo {
  descriptor: b"\n\x1agrpc/gcp/altscontext.proto\x12\x08grpc.gcp\x1a(grpc/gcp/transport_security_common.proto\"\xe7\x02\n\x0b\x41ltsContext\x12\x1c\n\x14\x61pplication_protocol\x18\x01 \x01(\t\x12\x17\n\x0frecord_protocol\x18\x02 \x01(\t\x12/\n\x0esecurity_level\x18\x03 \x01(\x0e\x32\x17.grpc.gcp.SecurityLevel\x12\x1c\n\x14peer_service_account\x18\x04 \x01(\t\x12\x1d\n\x15local_service_account\x18\x05 \x01(\t\x12\x38\n\x11peer_rpc_versions\x18\x06 \x01(\x0b\x32\x1d.grpc.gcp.RpcProtocolVersions\x12\x42\n\x0fpeer_attributes\x18\x07 \x03(\x0b\x32).grpc.gcp.AltsContext.PeerAttributesEntry\x1a\x35\n\x13PeerAttributesEntry\x12\x0b\n\x03key\x18\x01 \x01(\t\x12\r\n\x05value\x18\x02 \x01(\t:\x02\x38\x01\x42l\n\x15io.grpc.alts.internalB\x10\x41ltsContextProtoP\x01Z?google.golang.org/grpc/credentials/alts/internal/proto/grpc_gcpb\x06proto3",
  deps: &[
    &super::__unstable::GRPC_GCP_TRANSPORT_SECURITY_COMMON_DESCRIPTOR_INFO,
  ],
};
pub static GRPC_GCP_HANDSHAKER_DESCRIPTOR_INFO: ::protobuf::__internal::runtime::__unstable::DescriptorInfo = ::protobuf::__internal::runtime::__unstable::DescriptorInfo {
  descriptor: b"\n\x19grpc/gcp/handshaker.proto\x12\x08grpc.gcp\x1a(grpc/gcp/transport_security_common.proto\"Y\n\x08\x45ndpoint\x12\x12\n\nip_address\x18\x01 \x01(\t\x12\x0c\n\x04port\x18\x02 \x01(\x05\x12+\n\x08protocol\x18\x03 \x01(\x0e\x32\x19.grpc.gcp.NetworkProtocol\"\xb6\x01\n\x08Identity\x12\x19\n\x0fservice_account\x18\x01 \x01(\tH\x00\x12\x12\n\x08hostname\x18\x02 \x01(\tH\x00\x12\x36\n\nattributes\x18\x03 \x03(\x0b\x32\".grpc.gcp.Identity.AttributesEntry\x1a\x31\n\x0f\x41ttributesEntry\x12\x0b\n\x03key\x18\x01 \x01(\t\x12\r\n\x05value\x18\x02 \x01(\t:\x02\x38\x01\x42\x10\n\x0eidentity_oneof\"\x95\x04\n\x17StartClientHandshakeReq\x12@\n\x1bhandshake_security_protocol\x18\x01 \x01(\x0e\x32\x1b.grpc.gcp.HandshakeProtocol\x12\x1d\n\x15\x61pplication_protocols\x18\x02 \x03(\t\x12\x18\n\x10record_protocols\x18\x03 \x03(\t\x12-\n\x11target_identities\x18\x04 \x03(\x0b\x32\x12.grpc.gcp.Identity\x12*\n\x0elocal_identity\x18\x05 \x01(\x0b\x32\x12.grpc.gcp.Identity\x12*\n\x0elocal_endpoint\x18\x06 \x01(\x0b\x32\x12.grpc.gcp.Endpoint\x12+\n\x0fremote_endpoint\x18\x07 \x01(\x0b\x32\x12.grpc.gcp.Endpoint\x12\x13\n\x0btarget_name\x18\x08 \x01(\t\x12\x33\n\x0crpc_versions\x18\t \x01(\x0b\x32\x1d.grpc.gcp.RpcProtocolVersions\x12\x16\n\x0emax_frame_size\x18\n \x01(\r\x12\x19\n\x0c\x61\x63\x63\x65ss_token\x18\x0b \x01(\tB\x03\x80\x01\x01\x12N\n\x1etransport_protocol_preferences\x18\x0c \x01(\x0b\x32&.grpc.gcp.TransportProtocolPreferences\"\x86\x01\n\x19ServerHandshakeParameters\x12\x18\n\x10record_protocols\x18\x01 \x03(\t\x12,\n\x10local_identities\x18\x02 \x03(\x0b\x32\x12.grpc.gcp.Identity\x12\x17\n\x05token\x18\x03 \x01(\tB\x03\x80\x01\x01H\x00\x88\x01\x01\x42\x08\n\x06_token\"\xfb\x03\n\x17StartServerHandshakeReq\x12\x1d\n\x15\x61pplication_protocols\x18\x01 \x03(\t\x12X\n\x14handshake_parameters\x18\x02 \x03(\x0b\x32:.grpc.gcp.StartServerHandshakeReq.HandshakeParametersEntry\x12\x10\n\x08in_bytes\x18\x03 \x01(\x0c\x12*\n\x0elocal_endpoint\x18\x04 \x01(\x0b\x32\x12.grpc.gcp.Endpoint\x12+\n\x0fremote_endpoint\x18\x05 \x01(\x0b\x32\x12.grpc.gcp.Endpoint\x12\x33\n\x0crpc_versions\x18\x06 \x01(\x0b\x32\x1d.grpc.gcp.RpcProtocolVersions\x12\x16\n\x0emax_frame_size\x18\x07 \x01(\r\x12N\n\x1etransport_protocol_preferences\x18\x08 \x01(\x0b\x32&.grpc.gcp.TransportProtocolPreferences\x1a_\n\x18HandshakeParametersEntry\x12\x0b\n\x03key\x18\x01 \x01(\x05\x12\x32\n\x05value\x18\x02 \x01(\x0b\x32#.grpc.gcp.ServerHandshakeParameters:\x02\x38\x01\"G\n\x17NextHandshakeMessageReq\x12\x10\n\x08in_bytes\x18\x01 \x01(\x0c\x12\x1a\n\x12network_latency_ms\x18\x02 \x01(\r\"\xc5\x01\n\rHandshakerReq\x12\x39\n\x0c\x63lient_start\x18\x01 \x01(\x0b\x32!.grpc.gcp.StartClientHandshakeReqH\x00\x12\x39\n\x0cserver_start\x18\x02 \x01(\x0b\x32!.grpc.gcp.StartServerHandshakeReqH\x00\x12\x31\n\x04next\x18\x03 \x01(\x0b\x32!.grpc.gcp.NextHandshakeMessageReqH\x00\x42\x0b\n\treq_oneof\"\xe2\x02\n\x10HandshakerResult\x12\x1c\n\x14\x61pplication_protocol\x18\x01 \x01(\t\x12\x17\n\x0frecord_protocol\x18\x02 \x01(\t\x12\x10\n\x08key_data\x18\x03 \x01(\x0c\x12)\n\rpeer_identity\x18\x04 \x01(\x0b\x32\x12.grpc.gcp.Identity\x12*\n\x0elocal_identity\x18\x05 \x01(\x0b\x32\x12.grpc.gcp.Identity\x12\x19\n\x11keep_channel_open\x18\x06 \x01(\x08\x12\x38\n\x11peer_rpc_versions\x18\x07 \x01(\x0b\x32\x1d.grpc.gcp.RpcProtocolVersions\x12\x16\n\x0emax_frame_size\x18\x08 \x01(\r\x12\x41\n\x12transport_protocol\x18\t \x01(\x0b\x32%.grpc.gcp.NegotiatedTransportProtocol\"1\n\x10HandshakerStatus\x12\x0c\n\x04\x63ode\x18\x01 \x01(\r\x12\x0f\n\x07\x64\x65tails\x18\x02 \x01(\t\"\x94\x01\n\x0eHandshakerResp\x12\x12\n\nout_frames\x18\x01 \x01(\x0c\x12\x16\n\x0e\x62ytes_consumed\x18\x02 \x01(\r\x12*\n\x06result\x18\x03 \x01(\x0b\x32\x1a.grpc.gcp.HandshakerResult\x12*\n\x06status\x18\x04 \x01(\x0b\x32\x1a.grpc.gcp.HandshakerStatus*J\n\x11HandshakeProtocol\x12\"\n\x1eHANDSHAKE_PROTOCOL_UNSPECIFIED\x10\x00\x12\x07\n\x03TLS\x10\x01\x12\x08\n\x04\x41LTS\x10\x02*E\n\x0fNetworkProtocol\x12 \n\x1cNETWORK_PROTOCOL_UNSPECIFIED\x10\x00\x12\x07\n\x03TCP\x10\x01\x12\x07\n\x03UDP\x10\x02\x32[\n\x11HandshakerService\x12\x46\n\x0b\x44oHandshake\x12\x17.grpc.gcp.HandshakerReq\x1a\x18.grpc.gcp.HandshakerResp\"\x00(\x01\x30\x01\x42k\n\x15io.grpc.alts.internalB\x0fHandshakerProtoP\x01Z?google.golang.org/grpc/credentials/alts/internal/proto/grpc_gcpb\x06proto3",
  deps: &[
    &super::__unstable::GRPC_GCP_TRANSPORT_SECURITY_COMMON_DESCRIPTOR_INFO,
  ],
};
pub static GRPC_GCP_TRANSPORT_SECURITY_COMMON_DESCRIPTOR_INFO: ::protobuf::__internal::runtime::__unstable::DescriptorInfo = ::protobuf::__internal::runtime::__unstable::DescriptorInfo {
  descriptor: b"\n(grpc/gcp/transport_security_common.proto\x12\x08grpc.gcp\"\xbe\x01\n\x13RpcProtocolVersions\x12>\n\x0fmax_rpc_version\x18\x01 \x01(\x0b\x32%.grpc.gcp.RpcProtocolVersions.Version\x12>\n\x0fmin_rpc_version\x18\x02 \x01(\x0b\x32%.grpc.gcp.RpcProtocolVersions.Version\x1a\'\n\x07Version\x12\r\n\x05major\x18\x01 \x01(\r\x12\r\n\x05minor\x18\x02 \x01(\r\":\n\x1cTransportProtocolPreferences\x12\x1a\n\x12transport_protocol\x18\x01 \x03(\t\"9\n\x1bNegotiatedTransportProtocol\x12\x1a\n\x12transport_protocol\x18\x01 \x01(\t*Q\n\rSecurityLevel\x12\x11\n\rSECURITY_NONE\x10\x00\x12\x12\n\x0eINTEGRITY_ONLY\x10\x01\x12\x19\n\x15INTEGRITY_AND_PRIVACY\x10\x02\x42x\n\x15io.grpc.alts.internalB\x1cTransportSecurityCommonProtoP\x01Z?google.golang.org/grpc/credentials/alts/internal/proto/grpc_gcpb\x06proto3",
  deps: &[
  ],
};
}
