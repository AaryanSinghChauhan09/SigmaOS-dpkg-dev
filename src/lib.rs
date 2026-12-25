#![forbid(unsafe_code)]
#![warn(missing_docs)]

//! SigmaOS package build & control-metadata toolchain (`SigmaOS-dpkg-dev`).
//!
//! Provides deterministic parsing, validation, substitution-variable expansion,
//! control-file generation, source-manifest (`.dsc`) and upload-manifest
//! (`.changes`) synthesis, and build-pipeline planning for SigmaOS packages.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Component, Path, PathBuf};

use thiserror::Error;

/// Errors returned by `SigmaOS-dpkg-dev` operations.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum DpkgDevError {
    /// Input path contains traversal (`..`) or escapes the allowed root.
    #[error("unsafe path rejected: {0}")]
    UnsafePath(String),

    /// Floating suite name (e.g. `stable`, `testing`) is disallowed.
    #[error("floating suite '{0}' is disallowed; use a pinned suite")]
    FloatingSuite(String),

    /// Control or changelog syntax / validation error.
    #[error("metadata validation error: {0}")]
    Validation(String),

    /// Requested binary package was not found in control metadata.
    #[error("binary package '{0}' not found")]
    UnknownPackage(String),

    /// I/O failure during read or write.
    #[error("I/O error: {0}")]
    Io(String),
}

/// Supported target architectures for SigmaOS packages.
pub const SUPPORTED_ARCHES: &[&str] = &["any", "all", "amd64", "arm64", "riscv64"];

/// Floating suite names that must be rejected for reproducible builds.
pub const FLOATING_SUITES: &[&str] = &["stable", "testing", "oldstable", "oldoldstable"];

/// Parsed source stanza from a `control` file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceStanza {
    /// Source package name.
    pub source: String,
    /// Archive section (e.g. `utils`, `admin`).
    pub section: String,
    /// Package priority (e.g. `optional`, `required`).
    pub priority: String,
    /// Maintainer identity (`Name <email>`).
    pub maintainer: String,
    /// Build-time dependencies.
    pub build_depends: Vec<String>,
    /// Policy standards version.
    pub standards_version: String,
}

/// Parsed binary package stanza from a `control` file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BinaryStanza {
    /// Binary package name.
    pub package: String,
    /// Target architecture (`any`, `all`, `amd64`, `arm64`, `riscv64`).
    pub architecture: String,
    /// Runtime dependencies (may include `${...}` substvars).
    pub depends: Vec<String>,
    /// Short and extended description.
    pub description: String,
}

/// Complete parsed `control` file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ControlFile {
    /// Source package metadata.
    pub source: SourceStanza,
    /// One or more binary package definitions.
    pub binaries: Vec<BinaryStanza>,
}

/// Parsed top entry from a `changelog` file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangelogHeader {
    /// Source package name.
    pub package: String,
    /// Package version string.
    pub version: String,
    /// Pinned target suite.
    pub suite: String,
    /// Upload urgency.
    pub urgency: String,
}

/// File digest record used in `.dsc` and `.changes` manifests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChecksumEntry {
    /// SHA-256 hex digest.
    pub sha256: String,
    /// File size in bytes.
    pub size: u64,
    /// Relative file name.
    pub filename: String,
}

/// Structured result of a `buildpackage` plan or execution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildPlan {
    /// Source package name.
    pub source: String,
    /// Package version.
    pub version: String,
    /// Target architecture.
    pub architecture: String,
    /// Target suite.
    pub suite: String,
    /// Whether this was a dry-run.
    pub dry_run: bool,
    /// Binary packages to be produced.
    pub binary_packages: Vec<String>,
    /// Ordered build steps.
    pub steps: Vec<String>,
    /// Output `.changes` manifest content.
    pub changes_manifest: String,
}

/// Validate that a relative or provided path contains no `..` traversal components.
pub fn validate_safe_path(path: &Path) -> Result<(), DpkgDevError> {
    for comp in path.components() {
        if matches!(comp, Component::ParentDir) {
            return Err(DpkgDevError::UnsafePath(path.display().to_string()));
        }
    }
    Ok(())
}

/// Validate a SigmaOS/Debian-compatible package name.
pub fn validate_package_name(name: &str) -> Result<(), DpkgDevError> {
    let trimmed = name.trim();
    if trimmed.len() < 2 {
        return Err(DpkgDevError::Validation(format!(
            "package name '{trimmed}' must be at least 2 characters"
        )));
    }
    let mut chars = trimmed.chars();
    let first = chars.next().unwrap_or_default();
    if !first.is_ascii_lowercase() && !first.is_ascii_digit() {
        return Err(DpkgDevError::Validation(format!(
            "package name '{trimmed}' must start with lowercase ASCII alphanumeric"
        )));
    }
    if !chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '+' | '-' | '.'))
    {
        return Err(DpkgDevError::Validation(format!(
            "package name '{trimmed}' contains invalid characters"
        )));
    }
    Ok(())
}

/// Validate a target architecture token.
pub fn validate_architecture(arch: &str) -> Result<(), DpkgDevError> {
    let trimmed = arch.trim();
    if SUPPORTED_ARCHES.contains(&trimmed) {
        Ok(())
    } else {
        Err(DpkgDevError::Validation(format!(
            "unsupported architecture '{trimmed}'"
        )))
    }
}

/// Validate a suite name, rejecting floating suites (`stable`, `testing`, etc.).
pub fn validate_suite(suite: &str) -> Result<(), DpkgDevError> {
    let trimmed = suite.trim();
    if trimmed.is_empty() {
        return Err(DpkgDevError::Validation("suite cannot be empty".into()));
    }
    if FLOATING_SUITES.contains(&trimmed) {
        return Err(DpkgDevError::FloatingSuite(trimmed.to_string()));
    }
    Ok(())
}

/// Parse Deb822 stanzas separated by blank lines into ordered key-value maps.
fn parse_stanzas(input: &str) -> Result<Vec<BTreeMap<String, String>>, DpkgDevError> {
    let mut stanzas = Vec::new();
    let mut current: BTreeMap<String, String> = BTreeMap::new();
    let mut last_key: Option<String> = None;

    for raw_line in input.lines() {
        if raw_line.trim().is_empty() {
            if !current.is_empty() {
                stanzas.push(current);
                current = BTreeMap::new();
                last_key = None;
            }
            continue;
        }
        if raw_line.starts_with('#') {
            continue;
        }
        if raw_line.starts_with(' ') || raw_line.starts_with('\t') {
            let key = last_key.as_ref().ok_or_else(|| {
                DpkgDevError::Validation("continuation line without preceding field".into())
            })?;
            let existing = current.get_mut(key).ok_or_else(|| {
                DpkgDevError::Validation("internal error tracking continuation key".into())
            })?;
            existing.push('\n');
            existing.push_str(raw_line.trim_end());
            continue;
        }
        let (k, v) = raw_line.split_once(':').ok_or_else(|| {
            DpkgDevError::Validation(format!("malformed control line: '{raw_line}'"))
        })?;
        let key = k.trim().to_string();
        let val = v.trim().to_string();
        current.insert(key.clone(), val);
        last_key = Some(key);
    }

    if !current.is_empty() {
        stanzas.push(current);
    }

    Ok(stanzas)
}

fn split_csv_list(raw: Option<&String>) -> Vec<String> {
    raw.map(|s| {
        s.split(',')
            .map(str::trim)
            .filter(|item| !item.is_empty())
            .map(ToString::to_string)
            .collect()
    })
    .unwrap_or_default()
}

/// Parse and validate a `control` file string.
pub fn parse_control(input: &str) -> Result<ControlFile, DpkgDevError> {
    let stanzas = parse_stanzas(input)?;
    if stanzas.len() < 2 {
        return Err(DpkgDevError::Validation(
            "control file must contain a Source stanza and at least one Package stanza".into(),
        ));
    }

    let src = &stanzas[0];
    let source_name = src
        .get("Source")
        .cloned()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| DpkgDevError::Validation("missing Source field".into()))?;
    validate_package_name(&source_name)?;

    let maintainer = src
        .get("Maintainer")
        .cloned()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| DpkgDevError::Validation("missing Maintainer field".into()))?;

    let source = SourceStanza {
        source: source_name,
        section: src.get("Section").cloned().unwrap_or_else(|| "misc".into()),
        priority: src
            .get("Priority")
            .cloned()
            .unwrap_or_else(|| "optional".into()),
        maintainer,
        build_depends: split_csv_list(src.get("Build-Depends")),
        standards_version: src
            .get("Standards-Version")
            .cloned()
            .unwrap_or_else(|| "4.7.0".into()),
    };

    let mut binaries = Vec::with_capacity(stanzas.len() - 1);
    for stanza in &stanzas[1..] {
        let pkg = stanza
            .get("Package")
            .cloned()
            .filter(|s| !s.is_empty())
            .ok_or_else(|| {
                DpkgDevError::Validation("binary stanza missing Package field".into())
            })?;
        validate_package_name(&pkg)?;

        let arch = stanza
            .get("Architecture")
            .cloned()
            .filter(|s| !s.is_empty())
            .ok_or_else(|| {
                DpkgDevError::Validation(format!("binary '{pkg}' missing Architecture"))
            })?;
        validate_architecture(&arch)?;

        let description = stanza
            .get("Description")
            .cloned()
            .filter(|s| !s.is_empty())
            .ok_or_else(|| {
                DpkgDevError::Validation(format!("binary '{pkg}' missing Description"))
            })?;

        binaries.push(BinaryStanza {
            package: pkg,
            architecture: arch,
            depends: split_csv_list(stanza.get("Depends")),
            description,
        });
    }

    Ok(ControlFile { source, binaries })
}

/// Parse the top header line of a `changelog` file.
pub fn parse_changelog_header(input: &str) -> Result<ChangelogHeader, DpkgDevError> {
    let first_line = input
        .lines()
        .find(|line| !line.trim().is_empty())
        .ok_or_else(|| DpkgDevError::Validation("changelog is empty".into()))?;

    let (pkg_part, rest) = first_line
        .split_once('(')
        .ok_or_else(|| DpkgDevError::Validation("changelog header missing '(version)'".into()))?;
    let package = pkg_part.trim().to_string();
    validate_package_name(&package)?;

    let (version_part, after_ver) = rest
        .split_once(')')
        .ok_or_else(|| DpkgDevError::Validation("changelog header missing closing ')'".into()))?;
    let version = version_part.trim().to_string();
    if version.is_empty() {
        return Err(DpkgDevError::Validation(
            "changelog version cannot be empty".into(),
        ));
    }

    let (suite_part, meta_part) = after_ver.split_once(';').ok_or_else(|| {
        DpkgDevError::Validation("changelog header missing ';' before urgency".into())
    })?;
    let suite = suite_part.trim().to_string();
    validate_suite(&suite)?;

    let urgency = meta_part
        .trim()
        .strip_prefix("urgency=")
        .map(str::trim)
        .filter(|u| !u.is_empty())
        .ok_or_else(|| DpkgDevError::Validation("changelog header missing urgency=".into()))?
        .to_string();

    Ok(ChangelogHeader {
        package,
        version,
        suite,
        urgency,
    })
}

/// Parse `key=value` substitution variables (e.g., `shlibs:Depends=libc6 (>= 2.38)`).
pub fn parse_substvars(input: &str) -> BTreeMap<String, String> {
    let mut vars = BTreeMap::new();
    for line in input.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = trimmed.split_once('=') {
            vars.insert(k.trim().to_string(), v.trim().to_string());
        }
    }
    vars
}

/// Generate a binary `control` stanza with `${...}` substvars expanded.
pub fn generate_binary_control(
    control: &ControlFile,
    changelog: &ChangelogHeader,
    package_name: &str,
    substvars: &BTreeMap<String, String>,
    target_arch: Option<&str>,
) -> Result<String, DpkgDevError> {
    let bin = control
        .binaries
        .iter()
        .find(|b| b.package == package_name)
        .ok_or_else(|| DpkgDevError::UnknownPackage(package_name.to_string()))?;

    let arch = match (bin.architecture.as_str(), target_arch) {
        ("all", _) => "all".to_string(),
        (_, Some(t)) => {
            validate_architecture(t)?;
            t.to_string()
        }
        (a, None) => a.to_string(),
    };

    let mut vars = substvars.clone();
    vars.entry("source:Version".into())
        .or_insert_with(|| changelog.version.clone());
    vars.entry("binary:Version".into())
        .or_insert_with(|| changelog.version.clone());

    let mut resolved_deps = Vec::new();
    for dep in &bin.depends {
        let expanded = expand_substvars(dep, &vars);
        for item in expanded.split(',') {
            let t = item.trim();
            if !t.is_empty() {
                resolved_deps.push(t.to_string());
            }
        }
    }

    let mut out = String::new();
    out.push_str(&format!("Package: {}\n", bin.package));
    out.push_str(&format!("Source: {}\n", control.source.source));
    out.push_str(&format!("Version: {}\n", changelog.version));
    out.push_str(&format!("Architecture: {}\n", arch));
    out.push_str(&format!("Maintainer: {}\n", control.source.maintainer));
    out.push_str(&format!("Section: {}\n", control.source.section));
    out.push_str(&format!("Priority: {}\n", control.source.priority));
    if !resolved_deps.is_empty() {
        out.push_str(&format!("Depends: {}\n", resolved_deps.join(", ")));
    }
    out.push_str(&format!("Description: {}\n", bin.description));
    Ok(out)
}

fn expand_substvars(input: &str, vars: &BTreeMap<String, String>) -> String {
    let mut out = input.to_string();
    for (k, v) in vars {
        let token = format!("${{{k}}}");
        out = out.replace(&token, v);
    }
    // Strip any unresolved optional ${...} placeholders cleanly.
    let mut cleaned = String::with_capacity(out.len());
    let mut rest = out.as_str();
    while let Some(start) = rest.find("${") {
        cleaned.push_str(&rest[..start]);
        if let Some(end) = rest[start..].find('}') {
            rest = &rest[start + end + 1..];
        } else {
            cleaned.push_str(&rest[start..]);
            rest = "";
            break;
        }
    }
    cleaned.push_str(rest);
    cleaned
}

/// Compute SHA-256 hex digest of arbitrary bytes (pure Rust, `#![forbid(unsafe_code)]`).
pub fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];

    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = data.to_vec();
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in padded.chunks_exact(64) {
        let mut w = [0u32; 64];
        for (i, word) in w.iter_mut().take(16).enumerate() {
            let b = &chunk[i * 4..i * 4 + 4];
            *word = u32::from_be_bytes([b[0], b[1], b[2], b[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut hex = String::with_capacity(64);
    for word in h {
        hex.push_str(&format!("{word:08x}"));
    }
    hex
}

/// Collect deterministic SHA-256 checksum entries for files inside `dir`.
pub fn collect_checksums(dir: &Path) -> Result<Vec<ChecksumEntry>, DpkgDevError> {
    validate_safe_path(dir)?;
    let entries = fs::read_dir(dir).map_err(|e| DpkgDevError::Io(e.to_string()))?;
    let mut files: Vec<(String, PathBuf)> = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| DpkgDevError::Io(e.to_string()))?;
        let path = entry.path();
        if path.is_file() {
            let name = entry.file_name().to_string_lossy().to_string();
            files.push((name, path));
        }
    }
    files.sort_by(|a, b| a.0.cmp(&b.0));

    let mut out = Vec::with_capacity(files.len());
    for (filename, path) in files {
        let bytes = fs::read(&path).map_err(|e| DpkgDevError::Io(e.to_string()))?;
        out.push(ChecksumEntry {
            sha256: sha256_hex(&bytes),
            size: bytes.len() as u64,
            filename,
        });
    }
    Ok(out)
}

/// Render a `.changes` upload manifest from control, changelog, and artifact digests.
pub fn generate_changes_manifest(
    control: &ControlFile,
    changelog: &ChangelogHeader,
    architecture: &str,
    checksums: &[ChecksumEntry],
) -> Result<String, DpkgDevError> {
    validate_architecture(architecture)?;
    let bins: Vec<&str> = control
        .binaries
        .iter()
        .map(|b| b.package.as_str())
        .collect();
    let mut out = String::new();
    out.push_str("Format: 1.8\n");
    out.push_str(&format!("Source: {}\n", control.source.source));
    out.push_str(&format!("Binary: {}\n", bins.join(" ")));
    out.push_str(&format!("Architecture: {architecture}\n"));
    out.push_str(&format!("Version: {}\n", changelog.version));
    out.push_str(&format!("Distribution: {}\n", changelog.suite));
    out.push_str(&format!("Urgency: {}\n", changelog.urgency));
    out.push_str(&format!("Maintainer: {}\n", control.source.maintainer));
    out.push_str("Checksums-Sha256:\n");
    for c in checksums {
        out.push_str(&format!(" {} {} {}\n", c.sha256, c.size, c.filename));
    }
    Ok(out)
}

/// Plan (and optionally emit in `--apply` mode) a package build pipeline.
pub fn plan_buildpackage(
    source_dir: &Path,
    out_dir: Option<&Path>,
    architecture: &str,
    dry_run: bool,
) -> Result<BuildPlan, DpkgDevError> {
    validate_safe_path(source_dir)?;
    if let Some(o) = out_dir {
        validate_safe_path(o)?;
    }
    validate_architecture(architecture)?;

    let control_path = source_dir.join("debian/control");
    let changelog_path = source_dir.join("debian/changelog");
    let control_raw =
        fs::read_to_string(&control_path).map_err(|e| DpkgDevError::Io(e.to_string()))?;
    let changelog_raw =
        fs::read_to_string(&changelog_path).map_err(|e| DpkgDevError::Io(e.to_string()))?;

    let control = parse_control(&control_raw)?;
    let changelog = parse_changelog_header(&changelog_raw)?;

    let binary_packages: Vec<String> = control.binaries.iter().map(|b| b.package.clone()).collect();

    let steps = vec![
        format!("validate source metadata for {}", control.source.source),
        format!("verify pinned suite '{}'", changelog.suite),
        format!("prepare build tree for architecture '{architecture}'"),
        format!(
            "generate binary control stanzas ({})",
            binary_packages.len()
        ),
        "compute SHA-256 artifact manifest (.changes)".into(),
    ];

    let changes_manifest = generate_changes_manifest(&control, &changelog, architecture, &[])?;

    if !dry_run {
        if let Some(o) = out_dir {
            fs::create_dir_all(o).map_err(|e| DpkgDevError::Io(e.to_string()))?;
            let changes_path = o.join(format!(
                "{}_{}_{}.changes",
                control.source.source, changelog.version, architecture
            ));
            fs::write(&changes_path, &changes_manifest)
                .map_err(|e| DpkgDevError::Io(e.to_string()))?;
        }
    }

    Ok(BuildPlan {
        source: control.source.source,
        version: changelog.version,
        architecture: architecture.to_string(),
        suite: changelog.suite,
        dry_run,
        binary_packages,
        steps,
        changes_manifest,
    })
}
