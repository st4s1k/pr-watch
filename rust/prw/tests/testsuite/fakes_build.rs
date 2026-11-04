//! Under nextest the fakes are built once by its setup script: no test process runs cargo again (a second build links
//! each fake over again: a missing file, a host killed by SIGKILL, a wait on cargo's lock).

use std::env;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use testkit::build_fakes;

#[test]
fn nextest_has_built_the_fakes_already_so_no_test_runs_cargo() {
    let folder = env::temp_dir().join(format!("prw-fakes-build-{}", std::process::id()));
    let target = folder.join("debug");
    fs::create_dir_all(&target).expect("a folder");
    let mark = folder.join("ran");
    let cargo: PathBuf = folder.join("cargo");
    fs::write(&cargo, format!("#!/bin/sh\ntouch '{}'\n", mark.display())).expect("a cargo");
    fs::set_permissions(&cargo, fs::Permissions::from_mode(0o755)).expect("executable");
    let manifest = PathBuf::from("Cargo.toml");
    assert!(!build_fakes(&cargo, &manifest, &target, true));
    assert!(!mark.exists(), "cargo ran under nextest");
    assert!(build_fakes(&cargo, &manifest, &target, false));
    assert!(mark.exists(), "cargo did not run for a plain cargo test");
    let _ = fs::remove_dir_all(&folder);
}
