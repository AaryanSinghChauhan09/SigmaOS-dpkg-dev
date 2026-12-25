# Changelog — SigmaOS-dpkg-dev

## Unreleased (Rolling)

- Implemented `sigmaos_dpkg_dev_lib` and `sigmaos-dpkg-dev` CLI with control/changelog validation, pinned-suite enforcement, substvars expansion, pure-Rust SHA-256 `.changes` generation, and `--dry-run`/`--apply`/`--json` `buildpackage` planning.
- Added 6 deterministic AAA integration tests in `tests/integration_test.rs`.
