# SigmaOS-dpkg-dev — Status, Connections & AI Agent Rules

> **Last Inspected:** 2026-12-25 · **License:** `GPL-3.0-or-later` · **Maturity:** `Implemented`

## 1. Current Working Status

- **Description:** SigmaOS Debian-compatible source/binary package build & control-metadata toolchain (dpkg-buildpackage, dpkg-source, dpkg-gencontrol, dpkg-genchanges)
- **Category / Domain:** `system` (Package Management & Distro Parity)
- **Primary Language:** `Rust` · **Source Files:** 2 (820 non-empty LOC) · **Dedicated Test Files:** 1
- **Rust Safety Guard (`#![forbid(unsafe_code)]`):** Yes

## 2. Connections

- **Provides:** `dpkg-dev`, `dpkg-buildpackage`, `dpkg-source`, `dpkg-gencontrol`, `dpkg-genchanges`
- **Depends On:** `SigmaOS-packages`, `SigmaOS-apt-cache`

## 3. AI Agent Rules & Competitor Parity

- Read `.agents/skills/sigmaos-dpkg-dev-maintenance/SKILL.md` before making changes.
- **Comparable Open-Source OS Benchmarks:** Arch pacman/libalpm + AUR, Debian trixie dpkg/apt/deb822/sbuild/lintian/piuparts/autopkgtest, LMDE/Mint apt-mint, NixOS declarative manifests, Fedora dnf, openSUSE zypper, FreeBSD pkg.
- Follow SigmaOS engineering standards: no stubs, SigmaOS identity only, single `main` branch, zero hardcoded secrets, AAA + FIRST tests.

<!-- sigmaos-whats-next:begin -->

## What's next

- **Declared maturity:** `Implemented`
- **Next milestone:** ELF NEEDED symbol-table resolver (dpkg-shlibdeps) and deb-buildpackage hook integration in SigmaOS-ISO
- **Test evidence:** cargo test --offline (6 AAA integration tests: control/changelog validation, substvars expansion, floating-suite rejection, path traversal guard, SHA-256 .changes manifest, dry-run/apply buildpackage)
- Declared next milestone: ELF NEEDED symbol-table resolver (dpkg-shlibdeps) and deb-buildpackage hook integration in SigmaOS-ISO
- Harden edge cases, extend differential tests against the reference behavior, and wire the component into the ISO image / dependent suites.
- Agent entry points: `AGENTS.md` (rules), `STATUS.md` (current state + fleet connections), `COMPONENT.toml` (contract), `wiki/` (full docs).

<!-- sigmaos-whats-next:end -->
