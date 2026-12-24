# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.14.12](https://github.com/grpc/grpc-rust/compare/tonic-v0.14.11...tonic-v0.14.12) - 2026-12-24

### Other

- Configure workspace lint to grpc's preferences ([#3163](https://github.com/grpc/grpc-rust/pull/3163))

## [0.14.11](https://github.com/grpc/grpc-rust/compare/tonic-v0.14.10...tonic-v0.14.11) - 2026-12-15

### Other

- Add helpers to avoid certificate copies. ([#3056](https://github.com/grpc/grpc-rust/pull/3056))
- Add documentation aronud max en/decoding size. ([#3096](https://github.com/grpc/grpc-rust/pull/3096))
- Documentation fix for hyper window sizes. ([#3053](https://github.com/grpc/grpc-rust/pull/3053))
- stop using rustls APIs deprecated in 0.23.49 ([#3137](https://github.com/grpc/grpc-rust/pull/3137))

## [0.14.10](https://github.com/grpc/grpc-rust/compare/tonic-v0.14.9...tonic-v0.14.10) - 2026-12-09

### Fixed

- *(codec)* don't end a cancelled request with END_STREAM ([#2985](https://github.com/grpc/grpc-rust/pull/2985))

### Other

- check unary request stream for single message and EOS ([#3121](https://github.com/grpc/grpc-rust/pull/3121))
- declare all dependencies in [workspace.dependencies]
- update hyper to 1.13.1
- fix test expectation due to upstream hyper bug fix ([#3110](https://github.com/grpc/grpc-rust/pull/3110))
- Fail with INTERNAL when request body ends partway. ([#3094](https://github.com/grpc/grpc-rust/pull/3094))
- *(deps)* Switch to tls_aws_lc ([#3103](https://github.com/grpc/grpc-rust/pull/3103))
- point compile_protos at tonic-prost-build ([#3078](https://github.com/grpc/grpc-rust/pull/3078))
- document Server::timeout semantics ([#2718](https://github.com/grpc/grpc-rust/pull/2718))
- updates for Rust 1.100 warnings ([#3063](https://github.com/grpc/grpc-rust/pull/3063))

## [0.14.9](https://github.com/grpc/grpc-rust/compare/tonic-v0.14.8...tonic-v0.14.9) - 2026-10-29

### Added

- *(transport)* expose h2 reset stream settings on Endpoint ([#2972](https://github.com/grpc/grpc-rust/pull/2972))

### Fixed

- *(server)* set a timer on HTTP/1 connections so hyper's header read timeout applies ([#2980](https://github.com/grpc/grpc-rust/pull/2980))

## [0.14.7](https://github.com/grpc/grpc-rust/compare/tonic-v0.14.6...tonic-v0.14.7) - 2026-10-26

### Fixed

- *(codec)* eliminate uninitialized memory in encode_item on unwind ([#2847](https://github.com/grpc/grpc-rust/pull/2847))
- *(transport)* drop listener before draining connections ([#2824](https://github.com/grpc/grpc-rust/pull/2824))
- fix/silence all clippy warnings ([#2807](https://github.com/grpc/grpc-rust/pull/2807))
- *(status)* map h2 FRAME_SIZE_ERROR to Code::Internal ([#2641](https://github.com/grpc/grpc-rust/pull/2641))
- *(codec)* respect server's enabled encodings when selecting response compression ([#2655](https://github.com/grpc/grpc-rust/pull/2655))

### Other

- *(deps)* require patched zstd ([#2962](https://github.com/grpc/grpc-rust/pull/2962))
- fix changelog duplicate and update repository URLs ([#2943](https://github.com/grpc/grpc-rust/pull/2943))
- *(deps)* require patched rustls-webpki and webpki-roots ([#2940](https://github.com/grpc/grpc-rust/pull/2940))
- handle ipv6 endpoints when tls is enabled ([#2423](https://github.com/grpc/grpc-rust/pull/2423))
- support immediate cancellation of streams without sending End-of-Stream ([#2791](https://github.com/grpc/grpc-rust/pull/2791))
- wrap connection_timeout in Fuse to prevent panic ([#2780](https://github.com/grpc/grpc-rust/pull/2780))
- License update ([#2749](https://github.com/grpc/grpc-rust/pull/2749))

## [0.14.6](https://github.com/hyperium/tonic/compare/tonic-v0.14.5...tonic-v0.14.6) - 2026-05-06

### Added

- *(transport/channel)* expose ServerCertVerifier API ([#2612](https://github.com/hyperium/tonic/pull/2612))

### Fixed

- map no trailers ok status to unknown ([#2543](https://github.com/hyperium/tonic/pull/2543))

### Other

- add max_frame_size to client Endpoint ([#2592](https://github.com/hyperium/tonic/pull/2592))
- Allow setting the HTTP/2 client header table size ([#2582](https://github.com/hyperium/tonic/pull/2582))
- update rust edition and version to 2024 and 1.88, respectively ([#2525](https://github.com/hyperium/tonic/pull/2525))
