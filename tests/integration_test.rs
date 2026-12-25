use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use sigmaos_dpkg_dev_lib::{
    collect_checksums, generate_binary_control, generate_changes_manifest, parse_changelog_header,
    parse_control, parse_substvars, plan_buildpackage, sha256_hex, validate_safe_path,
    DpkgDevError,
};

const SAMPLE_CONTROL: &str = "\
Source: sigmaos-hello
Section: utils
Priority: optional
Maintainer: SigmaOS Maintainers <maintainers@sigmaos.org>
Build-Depends: debhelper-compat (= 13)
Standards-Version: 4.7.0

Package: sigmaos-hello
Architecture: amd64
Depends: ${shlibs:Depends}, ${misc:Depends}, sigmaos-core (= ${binary:Version})
Description: SigmaOS greeting utility
 Minimal package build verification target.
";

const SAMPLE_CHANGELOG: &str = "\
sigmaos-hello (1.2.0-1) trixie; urgency=medium

  * Initial SigmaOS package build release.

 -- SigmaOS Maintainers <maintainers@sigmaos.org>  Thu, 24 Dec 2026 12:00:00 +0000
";

#[test]
fn parse_control_and_gencontrol_expand_substvars() {
    // Arrange
    let control = parse_control(SAMPLE_CONTROL).expect("valid control");
    let changelog = parse_changelog_header(SAMPLE_CHANGELOG).expect("valid changelog");
    let substvars = parse_substvars("shlibs:Depends=libc6 (>= 2.38)\nmisc:Depends=\n");

    // Act
    let rendered = generate_binary_control(
        &control,
        &changelog,
        "sigmaos-hello",
        &substvars,
        Some("arm64"),
    )
    .expect("gencontrol succeeds");

    // Assert
    assert!(rendered.contains("Package: sigmaos-hello\n"));
    assert!(rendered.contains("Version: 1.2.0-1\n"));
    assert!(rendered.contains("Architecture: arm64\n"));
    assert!(rendered.contains("Depends: libc6 (>= 2.38), sigmaos-core (= 1.2.0-1)\n"));
}

#[test]
fn changelog_rejects_floating_suites() {
    // Arrange
    let floating = "sigmaos-hello (1.0-1) stable; urgency=low\n";

    // Act
    let err = parse_changelog_header(floating).expect_err("floating suite must fail");

    // Assert
    assert_eq!(err, DpkgDevError::FloatingSuite("stable".into()));
}

#[test]
fn validate_safe_path_rejects_parent_traversal() {
    // Arrange
    let bad = Path::new("../etc/passwd");

    // Act
    let err = validate_safe_path(bad).expect_err("traversal must fail");

    // Assert
    assert!(matches!(err, DpkgDevError::UnsafePath(_)));
}

#[test]
fn sha256_matches_standard_vector_and_genchanges_emits_manifest() {
    // Arrange
    let control = parse_control(SAMPLE_CONTROL).expect("valid control");
    let changelog = parse_changelog_header(SAMPLE_CHANGELOG).expect("valid changelog");
    let tmp = std::env::temp_dir().join("sigmaos_dpkg_dev_test_artifacts");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).expect("create temp artifacts dir");
    fs::write(tmp.join("sigmaos-hello_1.2.0-1_amd64.deb"), b"abc").expect("write sample artifact");

    // Act
    let digest = sha256_hex(b"abc");
    let sums = collect_checksums(&tmp).expect("collect checksums");
    let changes =
        generate_changes_manifest(&control, &changelog, "amd64", &sums).expect("generate changes");
    let _ = fs::remove_dir_all(&tmp);

    // Assert
    assert_eq!(
        digest,
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert!(changes.contains("Distribution: trixie\n"));
    assert!(changes.contains("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad 3 sigmaos-hello_1.2.0-1_amd64.deb"));
}

#[test]
fn buildpackage_dry_run_does_not_write_and_apply_writes_changes() {
    // Arrange
    let root = std::env::temp_dir().join("sigmaos_dpkg_dev_test_pkg");
    let out = std::env::temp_dir().join("sigmaos_dpkg_dev_test_out");
    let _ = fs::remove_dir_all(&root);
    let _ = fs::remove_dir_all(&out);
    fs::create_dir_all(root.join("debian")).expect("create debian dir");
    fs::write(root.join("debian/control"), SAMPLE_CONTROL).expect("write control");
    fs::write(root.join("debian/changelog"), SAMPLE_CHANGELOG).expect("write changelog");

    // Act
    let dry_plan = plan_buildpackage(&root, Some(&out), "amd64", true).expect("dry-run succeeds");
    let dry_exists = out.exists();
    let apply_plan = plan_buildpackage(&root, Some(&out), "amd64", false).expect("apply succeeds");
    let changes_file = out.join("sigmaos-hello_1.2.0-1_amd64.changes");
    let apply_exists = changes_file.exists();
    let _ = fs::remove_dir_all(&root);
    let _ = fs::remove_dir_all(&out);

    // Assert
    assert!(dry_plan.dry_run);
    assert!(!dry_exists);
    assert!(!apply_plan.dry_run);
    assert!(apply_exists);
}

#[test]
fn unknown_binary_package_returns_error() {
    // Arrange
    let control = parse_control(SAMPLE_CONTROL).expect("valid control");
    let changelog = parse_changelog_header(SAMPLE_CHANGELOG).expect("valid changelog");

    // Act
    let err = generate_binary_control(&control, &changelog, "nonexistent", &BTreeMap::new(), None)
        .expect_err("unknown package must fail");

    // Assert
    assert_eq!(err, DpkgDevError::UnknownPackage("nonexistent".into()));
}
