# SigmaOS-dpkg-dev Wiki

`SigmaOS-dpkg-dev` is the SigmaOS source and binary package build & control-metadata toolchain (`sigmaos-dpkg-dev`).

## Implemented Features

- `validate-control`: Parses and validates Source and Binary stanzas, package names, and target architectures (`any`, `all`, `amd64`, `arm64`, `riscv64`).
- `gencontrol`: Expands `${source:Version}`, `${binary:Version}`, `${shlibs:Depends}`, and `${misc:Depends}` into binary `control` files.
- `genchanges`: Computes pure-Rust SHA-256 checksums across build artifacts and emits `Format: 1.8` `.changes` manifests.
- `buildpackage`: Validates pinned suites (rejecting `stable`/`testing`), blocks `..` path traversal, defaults to `--dry-run`, and supports `--apply` and `--json`.

## Verification

- `cargo fmt --check`
- `cargo clippy --offline --all-targets -- -D warnings`
- `cargo test --offline` (`6/6` AAA integration tests passing)
