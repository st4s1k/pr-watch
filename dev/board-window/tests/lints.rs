use prw_dev::ship::cargo::{Cargo, Checks};
use prw_dev::ship::lints::Lints;
use serde_json::json;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

fn temp(name: &str) -> PathBuf {
    let dir =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("lints-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn warning(lint: &str, file: &str, line: u64) -> String {
    json!({"reason": "compiler-message", "message": {
        "level": "warning",
        "code": {"code": lint},
        "message": "it is so",
        "spans": [{"is_primary": true, "file_name": file, "line_start": line, "column_start": 1}],
    }})
    .to_string()
}

fn output(warnings: &[(&str, &str, u64)]) -> String {
    warnings
        .iter()
        .map(|(lint, file, line)| warning(lint, file, *line) + "\n")
        .collect()
}

fn baseline(folder: &Path, counts: &serde_json::Value) {
    fs::write(folder.join(Lints::BASELINE), counts.to_string()).unwrap();
}

fn git(folder: &Path, args: &[&str]) {
    let ran = Command::new("git")
        .arg("-C")
        .arg(folder)
        .args(["-c", "user.name=t", "-c", "user.email=t@t"])
        .args([
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.hooksPath=/dev/null",
        ])
        .args(args)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .output()
        .unwrap();
    assert!(
        ran.status.success(),
        "{}",
        String::from_utf8_lossy(&ran.stderr)
    );
}

fn program(path: &Path, text: &str) {
    fs::write(path, text).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

fn warning_cargo(dir: &Path) -> PathBuf {
    let cargo = dir.join("cargo");
    let line = warning("clippy::needless_return", "src/a.rs", 12);
    program(
        &cargo,
        &format!("#!/bin/sh\n[ \"$1\" = clippy ] && echo '{line}'\nexit 0\n"),
    );
    cargo
}

#[test]
fn a_warning_not_in_the_baseline_fails_and_names_its_lint_file_and_line() {
    let dir = temp("new");
    let said = output(&[
        ("clippy::needless_return", "src/a.rs", 12),
        ("clippy::needless_return", "src/a.rs", 12),
    ]);
    assert_eq!(
        Lints::of(&dir).verdict(&said, true),
        ["new warning: clippy::needless_return src/a.rs:12"]
    );
}

#[test]
fn a_baseline_count_above_todays_fails_and_todays_counts_pass() {
    let dir = temp("above");
    let said = output(&[("clippy::a", "src/a.rs", 1)]);
    baseline(&dir, &json!({"src/a.rs": {"clippy::a": 1}}));
    assert_eq!(Lints::of(&dir).verdict(&said, true), Vec::<String>::new());
    baseline(&dir, &json!({"src/a.rs": {"clippy::a": 2}}));
    let bad = Lints::of(&dir).verdict(&said, true);
    assert_eq!(bad.len(), 1, "{bad:?}");
    assert!(
        bad[0].contains("counts 2 clippy::a in src/a.rs, today there are 1"),
        "{bad:?}"
    );
}

#[test]
fn one_warning_fewer_in_one_file_and_one_more_in_another_still_fails() {
    let dir = temp("moved");
    baseline(
        &dir,
        &json!({"src/a.rs": {"clippy::a": 1}, "src/b.rs": {"clippy::a": 1}}),
    );
    let said = output(&[("clippy::a", "src/b.rs", 3), ("clippy::a", "src/b.rs", 9)]);
    let bad = Lints::of(&dir).verdict(&said, true);
    assert!(
        bad.contains(&"new warning: clippy::a src/b.rs:3".to_string())
            && bad.contains(&"new warning: clippy::a src/b.rs:9".to_string())
            && bad.iter().any(|line| line.contains("in src/a.rs")),
        "{bad:?}"
    );
}

#[test]
fn a_baseline_that_grew_past_origin_mains_fails() {
    let dir = temp("grew");
    baseline(&dir, &json!({"src/a.rs": {"clippy::a": 1}}));
    git(&dir, &["init", "-q"]);
    git(&dir, &["add", Lints::BASELINE]);
    git(&dir, &["commit", "-qm", "base"]);
    git(&dir, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    baseline(&dir, &json!({"src/a.rs": {"clippy::a": 2}}));
    let said = output(&[("clippy::a", "src/a.rs", 1), ("clippy::a", "src/a.rs", 2)]);
    let bad = Lints::of(&dir).verdict(&said, true);
    assert_eq!(bad.len(), 1, "{bad:?}");
    assert!(
        bad[0].contains("grew: clippy::a in src/a.rs was 1, now 2"),
        "{bad:?}"
    );
}

#[test]
fn a_clippy_that_fails_says_its_error_and_no_counts() {
    let dir = temp("broken");
    baseline(&dir, &json!({"src/a.rs": {"clippy::a": 1}}));
    let error = json!({"reason": "compiler-message", "message": {
        "level": "error", "rendered": "error: no such field", "spans": []}});
    let said = format!("{error}\nerror: could not compile\n");
    assert_eq!(
        Lints::of(&dir).verdict(&said, false),
        ["error: no such field", "error: could not compile"]
    );
}

#[test]
fn the_ships_clippy_step_fails_on_a_new_warning_and_its_log_names_it() {
    let dir = temp("ship");
    let (cargo, log) = (warning_cargo(&dir), dir.join("sessions/cargo-abc1234.log"));
    let bad = Cargo {
        root: &dir,
        log: &log,
        program: &cargo,
    }
    .free(&Checks {
        app: true,
        ..Default::default()
    });
    assert_eq!(bad, ["clippy"]);
    let said = fs::read_to_string(&log).unwrap();
    assert!(
        said.contains("new warning: clippy::needless_return src/a.rs:12\n"),
        "{said}"
    );
}

#[test]
fn the_ships_clippy_step_keeps_no_copy_of_clippys_json_when_it_fails_or_passes() {
    let dir = temp("nocopy");
    let (cargo, log) = (warning_cargo(&dir), dir.join("sessions/cargo-abc1234.log"));
    let copy = dir.join("sessions/cargo-abc1234.log.lints");
    let ship = Cargo {
        root: &dir,
        log: &log,
        program: &cargo,
    };
    let app = Checks {
        app: true,
        ..Default::default()
    };
    assert_eq!(ship.free(&app), ["clippy"]);
    assert!(!copy.exists(), "kept after a failing step");
    baseline(&dir, &json!({"src/a.rs": {"clippy::needless_return": 1}}));
    assert_eq!(ship.free(&app), Vec::<String>::new());
    assert!(!copy.exists(), "kept after a passing step");
}

#[test]
fn lints_write_puts_todays_counts_in_the_baseline() {
    let dir = temp("write");
    let cargo = warning_cargo(&dir);
    let ran = Command::new(env!("CARGO_BIN_EXE_prw-dev"))
        .args(["run", "lints", "--write"])
        .arg(&dir)
        .env("PR_WATCH_TOOLS", &dir)
        .env("CARGO", &cargo)
        .output()
        .unwrap();
    assert_eq!(
        ran.status.code(),
        Some(0),
        "{}{}",
        String::from_utf8_lossy(&ran.stdout),
        String::from_utf8_lossy(&ran.stderr)
    );
    let kept: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(dir.join(Lints::BASELINE)).unwrap()).unwrap();
    assert_eq!(kept, json!({"src/a.rs": {"clippy::needless_return": 1}}));
}

#[test]
fn a_commit_that_changes_only_a_baseline_runs_that_workspaces_check() {
    let of = |path: &str| Checks::of(&[path.to_string()]);
    assert!(of(Lints::BASELINE).app);
    assert_eq!(
        of("dev/board-window/clippy_baseline.json").crates,
        ["dev/board-window"]
    );
}

fn manifest(path: &str) -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    fs::read_to_string(root.join(path)).unwrap()
}

fn table(manifest: &str, name: &str) -> Vec<String> {
    manifest
        .lines()
        .skip_while(|line| !(line.starts_with('[') && line.ends_with(name)))
        .skip(1)
        .take_while(|line| !line.starts_with('['))
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(str::to_string)
        .collect()
}

#[test]
fn every_crate_takes_the_one_lint_table() {
    let root = manifest("Cargo.toml");
    for name in ["lints.clippy]", "lints.rust]"] {
        let lines = table(&root, name);
        assert!(!lines.is_empty(), "the root has no {name} table");
        for own in [
            "dev/board-window/Cargo.toml",
            "dev/ticketboard/crates/ticketboard/Cargo.toml",
        ] {
            assert_eq!(table(&manifest(own), name), lines, "{own} {name}");
        }
    }
    let members = root
        .lines()
        .skip_while(|line| *line != "members = [")
        .skip(1)
        .take_while(|line| *line != "]")
        .map(|line| line.trim().trim_end_matches(',').trim_matches('"'));
    for member in members {
        let own = format!("{member}/Cargo.toml");
        assert!(
            manifest(&own).contains("[lints]\nworkspace = true\n"),
            "{own} does not take the workspace lints"
        );
    }
}

#[test]
fn unwrap_and_expect_under_a_tests_folder_are_allowed_found_or_still_in_the_baseline() {
    let dir = temp("allowed");
    baseline(&dir, &json!({"tests/a.rs": {"clippy::unwrap_used": 3}}));
    let said = output(&[
        ("clippy::unwrap_used", "crates/a/tests/suite/b.rs", 1),
        ("clippy::expect_used", "tests/a.rs", 2),
        ("clippy::unwrap_used", "src/a.rs", 3),
        ("clippy::a", "tests/a.rs", 4),
    ]);
    assert_eq!(
        Lints::of(&dir).verdict(&said, true),
        [
            "new warning: clippy::unwrap_used src/a.rs:3",
            "new warning: clippy::a tests/a.rs:4"
        ]
    );
}

#[test]
fn the_ships_free_steps_also_run_clippy_with_the_dev_feature_and_a_failure_names_it() {
    let dir = temp("dev");
    let cargo = dir.join("cargo");
    let line = warning("clippy::needless_return", "src/a.rs", 12);
    program(
        &cargo,
        &format!("#!/bin/sh\necho \"$*\" >> '{0}/said'\n[ \"$1\" = clippy ] && [ \"$5\" = --features ] && echo '{line}'\nexit 0\n", dir.display()),
    );
    let log = dir.join("sessions/cargo-abc1234.log");
    let bad = Cargo {
        root: &dir,
        log: &log,
        program: &cargo,
    }
    .free(&Checks {
        app: true,
        ..Default::default()
    });
    assert_eq!(bad, ["dev clippy"]);
    let said = fs::read_to_string(dir.join("said")).unwrap();
    assert!(
        said.contains("clippy -p prw-window --all-targets --features dev --message-format=json\n"),
        "{said}"
    );
}

fn scoped(dir: &Path) -> Lints {
    let args: Vec<String> = ["clippy", "-p", "prw-window", "--all-targets"]
        .map(String::from)
        .to_vec();
    Lints::beside(dir, &args)
}

#[test]
fn a_scoped_run_does_not_call_a_count_in_a_file_it_did_not_see_stale() {
    let dir = temp("scoped-quiet");
    baseline(&dir, &json!({"crates/core/src/a.rs": {"clippy::a": 1}}));
    assert_eq!(scoped(&dir).verdict("", true), Vec::<String>::new());
}

#[test]
fn a_scoped_run_fails_on_a_new_warning_and_on_a_seen_file_that_shrank() {
    let dir = temp("scoped-new");
    baseline(
        &dir,
        &json!({"crates/core/src/a.rs": {"clippy::a": 1}, "crates/window/src/b.rs": {"clippy::b": 2}}),
    );
    let new = output(&[("clippy::c", "crates/window/src/c.rs", 7)]);
    assert_eq!(
        scoped(&dir).verdict(&new, true),
        ["new warning: clippy::c crates/window/src/c.rs:7"]
    );
    let less = output(&[("clippy::b", "crates/window/src/b.rs", 1)]);
    let bad = scoped(&dir).verdict(&less, true);
    assert_eq!(bad.len(), 1, "{bad:?}");
    assert!(
        bad[0].contains("counts 2 clippy::b in crates/window/src/b.rs, today there are 1"),
        "{bad:?}"
    );
}

#[test]
fn a_run_of_the_whole_workspace_still_calls_a_count_it_did_not_see_stale() {
    let dir = temp("whole-stale");
    baseline(&dir, &json!({"crates/core/src/a.rs": {"clippy::a": 1}}));
    let args: Vec<String> = Lints::ARGS.map(String::from).to_vec();
    assert_eq!(Lints::beside(&dir, &args).verdict("", true).len(), 1);
}
