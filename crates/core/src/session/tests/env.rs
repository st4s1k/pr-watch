#![cfg(unix)]

use super::trust;
use serde_json::Value;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

fn scratch_home(name: &str) -> PathBuf {
    let home = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../target/{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&home);
    fs::create_dir_all(&home).unwrap();
    std::env::set_var("HOME", &home);
    home
}

fn mode_of(path: &Path) -> u32 {
    fs::metadata(path).unwrap().permissions().mode() & 0o777
}

#[test]
fn trust_keeps_private_mode_and_existing_keys() {
    let home = scratch_home("trust-private");
    let file = home.join(".claude.json");
    let folder = home.join("repo");
    fs::create_dir_all(&folder).unwrap();
    fs::write(&file, r#"{"keep": 1}"#).unwrap();
    fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();

    trust(&folder).unwrap();

    assert_eq!(mode_of(&file), 0o600);
    let kept: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(kept["keep"], 1);
    assert_eq!(
        kept["projects"][folder.to_string_lossy().as_ref()]["hasTrustDialogAccepted"],
        true
    );
    let _ = fs::remove_dir_all(&home);
}

#[test]
fn trust_copies_group_readable_mode_unchanged() {
    let home = scratch_home("trust-group");
    let file = home.join(".claude.json");
    let folder = home.join("repo");
    fs::create_dir_all(&folder).unwrap();
    fs::write(&file, "{}").unwrap();
    fs::set_permissions(&file, fs::Permissions::from_mode(0o640)).unwrap();

    trust(&folder).unwrap();

    assert_eq!(mode_of(&file), 0o640);
    let _ = fs::remove_dir_all(&home);
}

#[test]
fn trust_creates_missing_file_with_private_mode() {
    let home = scratch_home("trust-missing");
    let file = home.join(".claude.json");
    let folder = home.join("repo");
    fs::create_dir_all(&folder).unwrap();

    trust(&folder).unwrap();

    assert_eq!(mode_of(&file), 0o600);
    let _ = fs::remove_dir_all(&home);
}

#[test]
fn trust_keeps_mode_across_two_calls() {
    let home = scratch_home("trust-twice");
    let file = home.join(".claude.json");
    let first = home.join("repo-one");
    let second = home.join("repo-two");
    fs::create_dir_all(&first).unwrap();
    fs::create_dir_all(&second).unwrap();
    fs::write(&file, "{}").unwrap();
    fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();

    trust(&first).unwrap();
    trust(&second).unwrap();

    assert_eq!(mode_of(&file), 0o600);
    let _ = fs::remove_dir_all(&home);
}

#[test]
fn endpoint_times_out_without_hanging() {
    let dir = std::env::temp_dir().join(format!("prw-env-timeout-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let script = dir.join("docker");
    fs::write(&script, "#!/bin/sh\nsleep 3600\n").unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();

    let out = super::endpoint_with(
        script.to_str().unwrap(),
        "orbstack",
        std::time::Duration::from_millis(100),
    );
    let _ = fs::remove_dir_all(&dir);
    assert_eq!(out, None);
}
