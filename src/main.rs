#![forbid(unsafe_code)]
#![warn(missing_docs)]

//! SigmaOS package build & control-metadata CLI (`sigmaos-dpkg-dev`).

use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

use sigmaos_dpkg_dev_lib::{
    collect_checksums, generate_binary_control, generate_changes_manifest, parse_changelog_header,
    parse_control, parse_substvars, plan_buildpackage, validate_safe_path, DpkgDevError,
};

fn print_usage() {
    println!(
        "sigmaos-dpkg-dev — SigmaOS package build & metadata toolchain\n\
         \n\
         USAGE:\n\
         \tsigmaos-dpkg-dev [--json] [--dry-run|--apply] <COMMAND> [OPTIONS]\n\
         \n\
         COMMANDS:\n\
         \tvalidate-control <path>                Validate a control metadata file\n\
         \tgencontrol --control <p> --changelog <p> --package <name> [--substvars <p>] [--arch <a>] [--out <p>]\n\
         \tgenchanges --control <p> --changelog <p> --artifacts <dir> [--arch <a>] [--out <p>]\n\
         \tbuildpackage --source <dir> [--out <dir>] [--arch <a>]\n\
         \t--help                                 Show this help message"
    );
}

fn json_escape(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
}

fn run(args: &[String]) -> Result<String, DpkgDevError> {
    let mut json_mode = false;
    let mut dry_run = true;
    let mut positional: Vec<String> = Vec::new();

    for a in args {
        match a.as_str() {
            "--json" => json_mode = true,
            "--dry-run" => dry_run = true,
            "--apply" => dry_run = false,
            "-h" | "--help" => {
                print_usage();
                return Ok(String::new());
            }
            _ => positional.push(a.clone()),
        }
    }

    if positional.is_empty() {
        print_usage();
        return Ok(String::new());
    }

    let cmd = positional[0].as_str();
    let rest = &positional[1..];

    match cmd {
        "validate-control" => {
            let path = rest.first().ok_or_else(|| {
                DpkgDevError::Validation("validate-control requires <path>".into())
            })?;
            let p = PathBuf::from(path);
            validate_safe_path(&p)?;
            let raw = fs::read_to_string(&p).map_err(|e| DpkgDevError::Io(e.to_string()))?;
            let ctrl = parse_control(&raw)?;
            if json_mode {
                Ok(format!(
                    "{{\"status\":\"ok\",\"source\":\"{}\",\"binaries\":{}}}",
                    json_escape(&ctrl.source.source),
                    ctrl.binaries.len()
                ))
            } else {
                Ok(format!(
                    "valid control: source={} binaries={}",
                    ctrl.source.source,
                    ctrl.binaries.len()
                ))
            }
        }
        "gencontrol" => {
            let control_p = flag_value(rest, "--control")
                .ok_or_else(|| DpkgDevError::Validation("missing --control".into()))?;
            let changelog_p = flag_value(rest, "--changelog")
                .ok_or_else(|| DpkgDevError::Validation("missing --changelog".into()))?;
            let pkg = flag_value(rest, "--package")
                .ok_or_else(|| DpkgDevError::Validation("missing --package".into()))?;
            let substvars_p = flag_value(rest, "--substvars");
            let arch = flag_value(rest, "--arch");
            let out_p = flag_value(rest, "--out");

            let cp = PathBuf::from(control_p);
            let chp = PathBuf::from(changelog_p);
            validate_safe_path(&cp)?;
            validate_safe_path(&chp)?;

            let ctrl = parse_control(
                &fs::read_to_string(&cp).map_err(|e| DpkgDevError::Io(e.to_string()))?,
            )?;
            let ch = parse_changelog_header(
                &fs::read_to_string(&chp).map_err(|e| DpkgDevError::Io(e.to_string()))?,
            )?;
            let sv = if let Some(sp) = substvars_p {
                let s_path = PathBuf::from(sp);
                validate_safe_path(&s_path)?;
                parse_substvars(
                    &fs::read_to_string(&s_path).map_err(|e| DpkgDevError::Io(e.to_string()))?,
                )
            } else {
                BTreeMap::new()
            };

            let rendered = generate_binary_control(&ctrl, &ch, &pkg, &sv, arch.as_deref())?;
            if !dry_run {
                if let Some(op) = out_p {
                    let opath = PathBuf::from(op);
                    validate_safe_path(&opath)?;
                    fs::write(&opath, &rendered).map_err(|e| DpkgDevError::Io(e.to_string()))?;
                }
            }
            if json_mode {
                Ok(format!(
                    "{{\"status\":\"ok\",\"dry_run\":{},\"package\":\"{}\",\"control\":\"{}\"}}",
                    dry_run,
                    json_escape(&pkg),
                    json_escape(&rendered)
                ))
            } else {
                Ok(rendered)
            }
        }
        "genchanges" => {
            let control_p = flag_value(rest, "--control")
                .ok_or_else(|| DpkgDevError::Validation("missing --control".into()))?;
            let changelog_p = flag_value(rest, "--changelog")
                .ok_or_else(|| DpkgDevError::Validation("missing --changelog".into()))?;
            let artifacts_p = flag_value(rest, "--artifacts")
                .ok_or_else(|| DpkgDevError::Validation("missing --artifacts".into()))?;
            let arch = flag_value(rest, "--arch").unwrap_or_else(|| "amd64".into());
            let out_p = flag_value(rest, "--out");

            let cp = PathBuf::from(control_p);
            let chp = PathBuf::from(changelog_p);
            let ap = PathBuf::from(artifacts_p);
            validate_safe_path(&cp)?;
            validate_safe_path(&chp)?;

            let ctrl = parse_control(
                &fs::read_to_string(&cp).map_err(|e| DpkgDevError::Io(e.to_string()))?,
            )?;
            let ch = parse_changelog_header(
                &fs::read_to_string(&chp).map_err(|e| DpkgDevError::Io(e.to_string()))?,
            )?;
            let sums = collect_checksums(&ap)?;
            let manifest = generate_changes_manifest(&ctrl, &ch, &arch, &sums)?;
            if !dry_run {
                if let Some(op) = out_p {
                    let opath = PathBuf::from(op);
                    validate_safe_path(&opath)?;
                    fs::write(&opath, &manifest).map_err(|e| DpkgDevError::Io(e.to_string()))?;
                }
            }
            if json_mode {
                Ok(format!(
                    "{{\"status\":\"ok\",\"dry_run\":{},\"files\":{},\"changes\":\"{}\"}}",
                    dry_run,
                    sums.len(),
                    json_escape(&manifest)
                ))
            } else {
                Ok(manifest)
            }
        }
        "buildpackage" => {
            let src_p = flag_value(rest, "--source")
                .ok_or_else(|| DpkgDevError::Validation("missing --source".into()))?;
            let out_p = flag_value(rest, "--out").map(PathBuf::from);
            let arch = flag_value(rest, "--arch").unwrap_or_else(|| "amd64".into());
            let plan = plan_buildpackage(
                PathBuf::from(src_p).as_path(),
                out_p.as_deref(),
                &arch,
                dry_run,
            )?;
            if json_mode {
                Ok(format!(
                    "{{\"status\":\"ok\",\"source\":\"{}\",\"version\":\"{}\",\"architecture\":\"{}\",\"suite\":\"{}\",\"dry_run\":{},\"steps\":{}}}",
                    json_escape(&plan.source),
                    json_escape(&plan.version),
                    json_escape(&plan.architecture),
                    json_escape(&plan.suite),
                    plan.dry_run,
                    plan.steps.len()
                ))
            } else {
                Ok(format!(
                    "buildpackage plan: {} {} ({}, suite={}, dry_run={})\n{}",
                    plan.source,
                    plan.version,
                    plan.architecture,
                    plan.suite,
                    plan.dry_run,
                    plan.steps.join("\n")
                ))
            }
        }
        other => Err(DpkgDevError::Validation(format!(
            "unknown subcommand '{other}'"
        ))),
    }
}

fn flag_value(args: &[String], flag: &str) -> Option<String> {
    let mut idx = 0;
    while idx + 1 < args.len() {
        if args[idx] == flag {
            return Some(args[idx + 1].clone());
        }
        idx += 1;
    }
    None
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    match run(&args) {
        Ok(out) => {
            if !out.is_empty() {
                println!("{out}");
            }
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
    }
}
