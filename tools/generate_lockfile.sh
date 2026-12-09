#!/bin/bash

# Generates the Cargo.lock that CI builds and tests with: every dependency,
# direct and transitive, at the minimum version allowed by the requirements in
# the dependency tree (`-Z minimal-versions`).  This makes CI builds
# reproducible and verifies that the minimum versions we declare actually work.
#
# Some crates we depend on declare minimum versions of their own dependencies
# that are too low to work.  Those are overridden below, each with the exact
# version it replaces, so that `cargo update` fails (and the override can be
# removed) once the minimum resolves to something else, e.g. after the
# upstream crate is fixed.
#
# Requires a nightly toolchain.

set -euo pipefail

cd "$(dirname "$0")/.."

# Prefer versions compatible with our MSRV.
CARGO_RESOLVER_INCOMPATIBLE_RUST_VERSIONS=fallback \
  cargo +nightly generate-lockfile -Z minimal-versions

# hickory-resolver (through 0.26.4) declares moka = "0.12" but uses
# `and_upsert_with`, which was added in moka 0.12.3.
cargo update -p moka@0.12.0 --precise 0.12.3

# der-parser (through 10.0.0) declares num-bigint = "0.4", but num-bigint
# 0.4.0 and 0.4.1 don't compile with Rust >= 1.73 (std's inherent
# `u64::div_ceil` shadows `num_integer::Integer::div_ceil`).
cargo update -p num-bigint@0.4.0 --precise 0.4.2

# rustls-native-certs (through 0.8.5) declares schannel = "0.1" but uses
# `ValidUses`, `CertContext::valid_uses`, and `CertContext::to_der`, which were
# added in schannel 0.1.8.  0.1.8 and 0.1.9 require a mutable `CertStore`, and
# 0.1.10 through 0.1.13 fail to enable the winapi features they need, so 0.1.14
# is the first version that works.
cargo update -p schannel@0.1.0 --precise 0.1.14

# idna depends on idna_adapter = "1", and idna_adapter 1.0.x is intentionally
# a no-op that rejects all non-ASCII domain names.  1.1.0 is the first version
# with a real (unicode-rs) backend.
cargo update -p idna_adapter@1.0.0 --precise 1.1.0
