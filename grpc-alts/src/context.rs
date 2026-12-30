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

//! Security information about an established ALTS connection.

use std::collections::BTreeMap;
use std::fmt;

use grpc::StatusCodeError;
use grpc::StatusError;
use grpc::credentials::SecurityInfo;
use grpc::credentials::SecurityLevel;

use crate::proto::grpc_gcp;

/// A version of the gRPC RPC protocol, as negotiated by ALTS.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RpcProtocolVersion {
    major: u32,
    minor: u32,
}

impl RpcProtocolVersion {
    /// Creates a new version.
    pub const fn new(major: u32, minor: u32) -> Self {
        Self { major, minor }
    }

    fn from_proto(v: grpc_gcp::rpc_protocol_versions::VersionView<'_>) -> Self {
        Self::new(v.major(), v.minor())
    }
}

impl fmt::Display for RpcProtocolVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.major, self.minor)
    }
}

/// A range of supported gRPC RPC protocol versions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RpcProtocolVersions {
    min: RpcProtocolVersion,
    max: RpcProtocolVersion,
}

impl RpcProtocolVersions {
    /// Creates a new range of versions, returning `None` if `min > max`.
    pub fn new(min: RpcProtocolVersion, max: RpcProtocolVersion) -> Option<Self> {
        (min <= max).then_some(Self { min, max })
    }

    pub fn from_proto(v: grpc_gcp::RpcProtocolVersionsView<'_>) -> Option<Self> {
        Self::new(
            RpcProtocolVersion::from_proto(v.min_rpc_version()),
            RpcProtocolVersion::from_proto(v.max_rpc_version()),
        )
    }

    pub fn to_proto(self) -> grpc_gcp::RpcProtocolVersions {
        let mut v = grpc_gcp::RpcProtocolVersions::new();
        v.max_rpc_version_mut().set_major(self.max.major);
        v.max_rpc_version_mut().set_minor(self.max.minor);
        v.min_rpc_version_mut().set_major(self.min.major);
        v.min_rpc_version_mut().set_minor(self.min.minor);
        v
    }

    /// Returns the highest version supported by both `self` and `peer`, or
    /// `None` if there is no common version.
    pub fn highest_common_version(&self, peer: &Self) -> Option<RpcProtocolVersion> {
        let max_common = self.max.min(peer.max);
        let min_common = self.min.max(peer.min);
        (max_common >= min_common).then_some(max_common)
    }
}

impl fmt::Display for RpcProtocolVersions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}, {}]", self.min, self.max)
    }
}

/// Security-related information about an established ALTS connection.
///
/// An `AltsContext` is stored in the attributes of the
/// [`SecurityInfo`] of every connection established using ALTS credentials.
/// Use [`AltsContext::from_security_info`] to retrieve it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AltsContext {
    application_protocol: String,
    record_protocol: String,
    security_level: SecurityLevel,
    peer_service_account: String,
    local_service_account: String,
    peer_rpc_versions: RpcProtocolVersions,
    peer_attributes: BTreeMap<String, String>,
}

impl AltsContext {
    /// Creates an `AltsContext` for testing purposes.
    #[cfg(test)]
    fn new_for_testing(
        peer_service_account: impl Into<String>,
        local_service_account: impl Into<String>,
    ) -> Self {
        let v = RpcProtocolVersion::new(2, 1);
        Self {
            application_protocol: String::new(),
            record_protocol: String::new(),
            security_level: SecurityLevel::PrivacyAndIntegrity,
            peer_service_account: peer_service_account.into(),
            local_service_account: local_service_account.into(),
            peer_rpc_versions: RpcProtocolVersions::new(v, v).unwrap(),
            peer_attributes: BTreeMap::new(),
        }
    }

    pub(crate) fn from_result(
        result: grpc_gcp::HandshakerResultView<'_>,
        peer_rpc_versions: RpcProtocolVersions,
    ) -> Self {
        let peer = result.peer_identity();
        Self {
            application_protocol: result.application_protocol().to_string(),
            record_protocol: result.record_protocol().to_string(),
            // We only support ALTSRP_GCM_AES128_REKEY, which always provides
            // privacy and integrity.
            security_level: SecurityLevel::PrivacyAndIntegrity,
            peer_service_account: peer.service_account().to_string(),
            local_service_account: result.local_identity().service_account().to_string(),
            peer_rpc_versions,
            peer_attributes: peer
                .attributes()
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
        }
    }

    /// Returns the `AltsContext` of a connection, or `None` if the connection
    /// was not established using ALTS.
    pub fn from_security_info(info: &SecurityInfo) -> Option<&AltsContext> {
        info.attributes().get::<AltsContext>()
    }

    /// Returns the security level of the connection.
    pub fn security_level(&self) -> SecurityLevel {
        self.security_level
    }

    /// Returns the peer's service account.
    pub fn peer_service_account(&self) -> &str {
        &self.peer_service_account
    }

    /// Returns the local service account.
    pub fn local_service_account(&self) -> &str {
        &self.local_service_account
    }
}

/// Checks whether the client's ALTS service account matches one of
/// `expected_service_accounts` using exact (case-sensitive) comparison.
///
/// Intended for server-side authorization of incoming RPCs (for example, using
/// `headers.connection_info().security_info()`). Returns `Ok(())` if the client
/// is authorized, or a [`StatusError`] with
/// [`StatusCodeError::PermissionDenied`] if the connection does not carry an
/// [`AltsContext`] or the peer's service account is not in
/// `expected_service_accounts`.
pub fn client_authorization_check(
    security_info: &SecurityInfo,
    expected_service_accounts: impl IntoIterator<Item = impl AsRef<str>>,
) -> grpc::Result<()> {
    let Some(ctx) = AltsContext::from_security_info(security_info) else {
        return Err(StatusError::new(
            StatusCodeError::PermissionDenied,
            "peer ALTS context not found",
        ));
    };
    let peer = ctx.peer_service_account();
    if expected_service_accounts
        .into_iter()
        .any(|sa| sa.as_ref() == peer)
    {
        Ok(())
    } else {
        Err(StatusError::new(
            StatusCodeError::PermissionDenied,
            format!("client {peer} is not authorized"),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn versions(min: (u32, u32), max: (u32, u32)) -> RpcProtocolVersions {
        RpcProtocolVersions::new(
            RpcProtocolVersion::new(min.0, min.1),
            RpcProtocolVersion::new(max.0, max.1),
        )
        .unwrap()
    }

    #[test]
    fn rejects_inverted_version_range() {
        assert_eq!(
            RpcProtocolVersions::new(RpcProtocolVersion::new(3, 0), RpcProtocolVersion::new(2, 9)),
            None
        );
        assert_eq!(
            RpcProtocolVersions::new(RpcProtocolVersion::new(2, 2), RpcProtocolVersion::new(2, 1)),
            None
        );
        let mut inverted = grpc_gcp::RpcProtocolVersions::new();
        inverted.min_rpc_version_mut().set_major(3);
        inverted.max_rpc_version_mut().set_major(2);
        assert_eq!(RpcProtocolVersions::from_proto(inverted.as_view()), None);
    }

    #[test]
    fn highest_common_version() {
        let local = versions((2, 1), (3, 5));
        assert_eq!(
            local.highest_common_version(&versions((1, 0), (3, 1))),
            Some(RpcProtocolVersion::new(3, 1))
        );
        assert_eq!(
            local.highest_common_version(&versions((3, 5), (4, 0))),
            Some(RpcProtocolVersion::new(3, 5))
        );
        assert_eq!(
            local.highest_common_version(&versions((2, 1), (2, 1))),
            Some(RpcProtocolVersion::new(2, 1))
        );
        assert_eq!(
            local.highest_common_version(&versions((1, 0), (2, 0))),
            None
        );
        assert_eq!(
            local.highest_common_version(&versions((3, 6), (5, 0))),
            None
        );
    }

    #[test]
    fn versions_proto_roundtrip() {
        let v = versions((2, 1), (3, 5));
        let proto = v.to_proto();
        assert_eq!(RpcProtocolVersions::from_proto(proto.as_view()), Some(v));
    }

    #[test]
    fn context_from_security_info() {
        let ctx = AltsContext::new_for_testing("peer@example", "local@example");
        let mut info = SecurityInfo::new("alts");
        assert_eq!(AltsContext::from_security_info(&info), None);
        *info.attributes_mut() = info.attributes().add(ctx.clone());
        let got = AltsContext::from_security_info(&info).unwrap();
        assert_eq!(got, &ctx);
        assert_eq!(got.peer_service_account(), "peer@example");
        assert_eq!(got.local_service_account(), "local@example");
    }

    #[test]
    fn client_authorization_check_cases() {
        let non_alts = SecurityInfo::new("tls");
        let err = client_authorization_check(&non_alts, ["peer@example"]).unwrap_err();
        assert_eq!(err.code(), StatusCodeError::PermissionDenied);

        let ctx = AltsContext::new_for_testing("peer@example", "local@example");
        let mut info = SecurityInfo::new("alts");
        *info.attributes_mut() = info.attributes().add(ctx);

        assert!(client_authorization_check(&info, ["other@example", "peer@example"]).is_ok());
        assert!(client_authorization_check(&info, &vec!["peer@example".to_string()]).is_ok());

        let err = client_authorization_check(&info, ["other@example"]).unwrap_err();
        assert_eq!(err.code(), StatusCodeError::PermissionDenied);
        assert!(err.message().contains("peer@example"), "{}", err.message());

        // Service account comparison must be case-sensitive.
        let err = client_authorization_check(&info, ["Peer@Example"]).unwrap_err();
        assert_eq!(err.code(), StatusCodeError::PermissionDenied);

        let err = client_authorization_check(&info, &[] as &[&str]).unwrap_err();
        assert_eq!(err.code(), StatusCodeError::PermissionDenied);
    }
}
