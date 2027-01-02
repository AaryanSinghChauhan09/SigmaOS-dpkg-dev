# SigmaOS-dpkg-dev

SigmaOS Debian-compatible source/binary package build & control-metadata toolchain (dpkg-buildpackage, dpkg-source, dpkg-gencontrol, dpkg-genchanges)

**Status:** Implemented · stability `beta` · rust · GPL-3.0-or-later

## Component Contract

- **Provides:** `dpkg-dev`, `dpkg-buildpackage`, `dpkg-source`, `dpkg-gencontrol`, `dpkg-genchanges`
- **Depends on:** `SigmaOS-packages`, `SigmaOS-apt-cache`
- **Test evidence:** `cargo test --offline (6 AAA integration tests: control/changelog validation, substvars expansion, floating-suite rejection, path traversal guard, SHA-256 .changes manifest, dry-run/apply buildpackage)`
- **Next milestone:** ELF NEEDED symbol-table resolver (dpkg-shlibdeps) and deb-buildpackage hook integration in SigmaOS-ISO

## Overview

SigmaOS source and binary package build & control-metadata toolchain (`sigmaos-dpkg-dev`).

## Capabilities

- **Control & Deb822 Validation (`validate-control`):** Parses source and binary stanzas, validates package names, target architectures (`any`, `all`, `amd64`, `arm64`, `riscv64`), and required metadata fields.
- **Substvars & Binary Control Generation (`gencontrol`):** Expands `${source:Version}`, `${binary:Version}`, `${shlibs:Depends}`, and `${misc:Depends}` into deterministic binary `control` files.
- **SHA-256 Upload Manifests (`genchanges`):** Computes pure-Rust SHA-256 digests and sizes across build artifacts to emit `Format: 1.8` `.changes` manifests.
- **Build Pipeline Planner (`buildpackage`):** Validates pinned suites (rejecting floating suites such as `stable` or `testing`), rejects `..` path traversal, defaults to `--dry-run`, and supports `--apply` and `--json`.

## Verification

```sh
cargo fmt --check
cargo clippy --offline --all-targets -- -D warnings
cargo test --offline
```

## See Also

- [SigmaOS](https://github.com/AaryanSinghChauhan09/SigmaOS) — fleet connector & registry
- [SigmaOS-meta](https://github.com/AaryanSinghChauhan09/SigmaOS-meta) — fleet status & agent guide
- [SigmaOS-ISO](https://github.com/AaryanSinghChauhan09/SigmaOS-ISO) — bootable images + installers

## Depends on

- [SigmaOS-packages](https://github.com/AaryanSinghChauhan09/SigmaOS-packages) — declared dependency
- [SigmaOS-apt-cache](https://github.com/AaryanSinghChauhan09/SigmaOS-apt-cache) — declared dependency

## Links

- [Repository](https://github.com/AaryanSinghChauhan09/SigmaOS-dpkg-dev)
- [README](../README.md) · [AGENTS](../AGENTS.md) · [COMPONENT.toml](../COMPONENT.toml)
- [SigmaOS Fleet Registry](https://github.com/AaryanSinghChauhan09/SigmaOS)
- [SigmaOS Documentation](https://github.com/AaryanSinghChauhan09/SigmaOS/wiki)
