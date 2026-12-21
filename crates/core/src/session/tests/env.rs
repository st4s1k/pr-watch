#![cfg(unix)]

use super::trust;
use prw_types::fresh_dir;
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
    let dir = fresh_dir("prw-env-timeout");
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

#[test]
fn trust_leaves_a_file_that_does_not_parse_as_it_was() {
    let home = scratch_home("trust-invalid");
    let file = home.join(".claude.json");
    let folder = home.join("repo");
    fs::create_dir_all(&folder).unwrap();
    fs::write(&file, r#"{"oauthAccount": {"half"#).unwrap();

    assert!(trust(&folder).is_err());

    assert_eq!(fs::read(&file).unwrap(), br#"{"oauthAccount": {"half"#);
    let _ = fs::remove_dir_all(&home);
}

#[test]
fn trust_leaves_a_file_that_is_not_an_object_as_it_was() {
    let home = scratch_home("trust-array");
    let file = home.join(".claude.json");
    let folder = home.join("repo");
    fs::create_dir_all(&folder).unwrap();
    fs::write(&file, "[]").unwrap();

    assert!(trust(&folder).is_err());

    assert_eq!(fs::read(&file).unwrap(), b"[]");
    let _ = fs::remove_dir_all(&home);
}

#[test]
fn trust_leaves_a_file_it_cannot_read_as_it_was() {
    let home = scratch_home("trust-unreadable");
    let file = home.join(".claude.json");
    let folder = home.join("repo");
    fs::create_dir_all(&folder).unwrap();
    fs::write(&file, r#"{"keep": 1}"#).unwrap();
    fs::set_permissions(&file, fs::Permissions::from_mode(0o000)).unwrap();
    let refused = fs::read(&file).is_err();

    let result = trust(&folder);

    fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();
    if refused {
        assert!(result.is_err());
        assert_eq!(fs::read(&file).unwrap(), br#"{"keep": 1}"#);
    } else {
        eprintln!("partly run: this user is not refused by a file mode");
    }
    let _ = fs::remove_dir_all(&home);
}

#[test]
fn two_trusts_at_once_both_keep_their_mark() {
    let home = scratch_home("trust-parallel");
    let file = home.join(".claude.json");
    for round in 0..20 {
        let first = home.join(format!("one-{round}"));
        let second = home.join(format!("two-{round}"));
        fs::create_dir_all(&first).unwrap();
        fs::create_dir_all(&second).unwrap();
        fs::write(&file, r#"{"keep": 1}"#).unwrap();
        let (a, b) = (first.clone(), second.clone());
        let one = std::thread::spawn(move || trust(&a).unwrap());
        let two = std::thread::spawn(move || trust(&b).unwrap());
        one.join().unwrap();
        two.join().unwrap();
        let kept: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
        for folder in [&first, &second] {
            assert_eq!(
                kept["projects"][folder.to_string_lossy().as_ref()]["hasTrustDialogAccepted"],
                true,
                "round {round}"
            );
        }
        assert_eq!(kept["keep"], 1);
    }
    let _ = fs::remove_dir_all(&home);
}

#[test]
fn trust_waits_for_a_file_another_program_is_still_writing() {
    let home = scratch_home("trust-retry");
    let file = home.join(".claude.json");
    let folder = home.join("repo");
    fs::create_dir_all(&folder).unwrap();
    fs::write(&file, r#"{"keep": "#).unwrap();
    let late = file.clone();
    let writer = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(300));
        fs::write(&late, r#"{"keep": 1}"#).unwrap();
    });

    trust(&folder).unwrap();

    writer.join().unwrap();
    let kept: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(kept["keep"], 1);
    assert_eq!(
        kept["projects"][folder.to_string_lossy().as_ref()]["hasTrustDialogAccepted"],
        true
    );
    let _ = fs::remove_dir_all(&home);
}

#[test]
fn trust_in_a_test_run_leaves_the_real_claude_json_and_its_lock_alone() {
    testkit::RealHome::refuse_as_home();
    let real = testkit::RealHome::path().unwrap();
    let file = real.join(".claude.json");
    let lock = real.join(".claude.json.prw.lock");
    let lock_before = lock.exists();
    let name = format!("prw-real-home-guard-{}", std::process::id());
    let folder = std::env::temp_dir().join(&name);
    fs::create_dir_all(&folder).unwrap();

    trust(&folder).unwrap();

    let after = fs::read_to_string(&file).unwrap_or_default();
    assert!(
        !after.contains(&name),
        "the real {} gained {name}",
        file.display()
    );
    assert_eq!(
        lock.exists(),
        lock_before,
        "the real lock {}",
        lock.display()
    );
    let _ = fs::remove_dir_all(&folder);
}
