# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.14.12](https://github.com/grpc/grpc-rust/compare/tonic-prost-build-v0.14.11...tonic-prost-build-v0.14.12) - 2026-12-24

### Other

- Configure workspace lint to grpc's preferences ([#3163](https://github.com/grpc/grpc-rust/pull/3163))

## [0.14.11](https://github.com/grpc/grpc-rust/compare/tonic-prost-build-v0.14.10...tonic-prost-build-v0.14.11) - 2026-12-15

### Other

- add doc comments around tonic use of prost-types. ([#3050](https://github.com/grpc/grpc-rust/pull/3050))

## [0.14.10](https://github.com/grpc/grpc-rust/compare/tonic-prost-build-v0.14.9...tonic-prost-build-v0.14.10) - 2026-12-09

### Other

- declare all dependencies in [workspace.dependencies]
- Fix mapping of well-known types when compiling a `FileDescriptorSet` ([#2994](https://github.com/grpc/grpc-rust/pull/2994))
- updates for Rust 1.100 warnings ([#3063](https://github.com/grpc/grpc-rust/pull/3063))

## [0.14.7](https://github.com/grpc/grpc-rust/compare/tonic-prost-build-v0.14.6...tonic-prost-build-v0.14.7) - 2026-10-26

### Fixed

- fix/silence all clippy warnings ([#2807](https://github.com/grpc/grpc-rust/pull/2807))

### Other

- fix changelog duplicate and update repository URLs ([#2943](https://github.com/grpc/grpc-rust/pull/2943))
- License update ([#2749](https://github.com/grpc/grpc-rust/pull/2749))

## [0.14.6](https://github.com/hyperium/tonic/compare/tonic-prost-build-v0.14.5...tonic-prost-build-v0.14.6) - 2026-05-06

### Other

- Support well known types resolved by prost to their rust counterparts ([#2544](https://github.com/hyperium/tonic/pull/2544))
- update rust edition and version to 2024 and 1.88, respectively ([#2525](https://github.com/hyperium/tonic/pull/2525))
