//! Under nextest the fakes are built once by its setup script: no test process runs cargo again (a second build links
//! each fake over again: a missing file, a host killed by SIGKILL, a wait on cargo's lock). A sandbox's fake is a symlink to that one built program.

use std::env;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use testkit::Sandbox;
use testkit::build_fakes;

use crate::common::PRW;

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

#[test]
fn a_sandboxs_fake_is_a_symlink_to_the_built_program() {
    let s = Sandbox::new(PRW);
    let gh = s.bin().join("gh");
    let kind = fs::symlink_metadata(&gh).expect("a fake gh").file_type();
    assert!(kind.is_symlink(), "the fake gh is not a symlink");
    assert_eq!(fs::read_link(&gh).expect("a link"), s.fake("fake-gh"));
    s.world(r#"{"answers": [{"args": ["api", "user"], "stdout": "me\n"}]}"#);
    assert_eq!(s.gh(&["api", "user"]).out, "me\n");
}
