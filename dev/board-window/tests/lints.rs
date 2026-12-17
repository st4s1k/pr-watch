use prw_dev::ship::cargo::{Cargo, Checks};
use prw_dev::ship::lints::Lints;
use serde_json::json;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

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

fn clean_cargo(dir: &Path) -> PathBuf {
    let cargo = dir.join("cargo-clean");
    program(&cargo, "#!/bin/sh\nexit 0\n");
    cargo
}

#[test]
fn every_warning_fails_and_names_its_lint_file_and_line() {
    let said = output(&[
        ("clippy::needless_return", "src/a.rs", 12),
        ("clippy::needless_return", "src/a.rs", 12),
    ]);
    assert_eq!(
        Lints::verdict(&said, true),
        ["warning: clippy::needless_return src/a.rs:12"]
    );
    assert_eq!(Lints::verdict("", true), Vec::<String>::new());
}

#[test]
fn a_clippy_that_fails_says_its_error() {
    let error = json!({"reason": "compiler-message", "message": {
        "level": "error", "rendered": "error: no such field", "spans": []}});
    let said = format!("{error}\nerror: could not compile\n");
    assert_eq!(
        Lints::verdict(&said, false),
        ["error: no such field", "error: could not compile"]
    );
}

#[test]
fn the_ships_clippy_step_fails_on_a_warning_and_its_log_names_it() {
    let dir = temp("ship");
    let (cargo, log) = (warning_cargo(&dir), dir.join("sessions/cargo-abc1234.log"));
    let bad = Cargo {
        root: &dir,
        log: &log,
        program: &cargo,
    }
    .run(
        &Checks {
            app: true,
            ..Default::default()
        },
        &mut |run| run(),
        &mut |_| {},
    );
    assert_eq!(bad, ["clippy"]);
    let said = fs::read_to_string(&log).unwrap();
    assert!(
        said.contains("warning: clippy::needless_return src/a.rs:12\n"),
        "{said}"
    );
}

#[test]
fn the_ships_clippy_step_keeps_no_copy_of_clippys_json_when_it_fails_or_passes() {
    let dir = temp("nocopy");
    let (cargo, log) = (warning_cargo(&dir), dir.join("sessions/cargo-abc1234.log"));
    let copy = dir.join("sessions/cargo-abc1234.log.lints");
    let app = Checks {
        app: true,
        ..Default::default()
    };
    let failing = Cargo {
        root: &dir,
        log: &log,
        program: &cargo,
    };
    assert_eq!(failing.run(&app, &mut |run| run(), &mut |_| {}), ["clippy"]);
    assert!(!copy.exists(), "kept after a failing step");
    let clean = clean_cargo(&dir);
    let passing = Cargo {
        root: &dir,
        log: &log,
        program: &clean,
    };
    assert_eq!(
        passing.run(&app, &mut |run| run(), &mut |_| {}),
        Vec::<String>::new()
    );
    assert!(!copy.exists(), "kept after a passing step");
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
            "dev/cargo-slot/Cargo.toml",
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
fn unwrap_and_expect_under_a_tests_folder_are_allowed() {
    let said = output(&[
        ("clippy::unwrap_used", "crates/a/tests/suite/b.rs", 1),
        ("clippy::expect_used", "tests/a.rs", 2),
        ("clippy::unwrap_used", "src/a.rs", 3),
        ("clippy::a", "tests/a.rs", 4),
    ]);
    assert_eq!(
        Lints::verdict(&said, true),
        [
            "warning: clippy::unwrap_used src/a.rs:3",
            "warning: clippy::a tests/a.rs:4"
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
        &format!("#!/bin/sh\necho \"$*\" >> '{0}/said'\n[ \"$1\" = clippy ] && [ \"$7\" = --features ] && echo '{line}'\nexit 0\n", dir.display()),
    );
    let log = dir.join("sessions/cargo-abc1234.log");
    let bad = Cargo {
        root: &dir,
        log: &log,
        program: &cargo,
    }
    .run(
        &Checks {
            app: true,
            ..Default::default()
        },
        &mut |run| run(),
        &mut |_| {},
    );
    assert_eq!(bad, ["dev clippy"]);
    let said = fs::read_to_string(dir.join("said")).unwrap();
    assert!(
        said.contains(
            "clippy -p prw-app -p prw-window --all-targets --features dev --message-format=json\n"
        ),
        "{said}"
    );
}

#[test]
fn a_baseline_file_left_in_a_folder_hides_no_warning() {
    let dir = temp("leftover");
    fs::write(
        dir.join("clippy_baseline.json"),
        json!({"src/a.rs": {"clippy::needless_return": 1}}).to_string(),
    )
    .unwrap();
    let (cargo, log) = (warning_cargo(&dir), dir.join("sessions/cargo-abc1234.log"));
    let bad = Cargo {
        root: &dir,
        log: &log,
        program: &cargo,
    }
    .run(
        &Checks {
            app: true,
            ..Default::default()
        },
        &mut |run| run(),
        &mut |_| {},
    );
    assert_eq!(bad, ["clippy"]);
    let said = fs::read_to_string(&log).unwrap();
    assert!(
        said.contains("warning: clippy::needless_return src/a.rs:12\n"),
        "{said}"
    );
}

#[test]
fn a_warning_inside_a_macro_expansion_unwinds_to_its_workspace_call_site() {
    let direct = json!({"reason": "compiler-message", "message": {
        "level": "warning",
        "code": {"code": "clippy::cloned_ref_to_slice_refs"},
        "message": "unnecessary use of `clone`",
        "spans": [{
            "is_primary": true,
            "file_name": "/rust/library/core/src/macros/mod.rs",
            "line_start": 45,
            "column_start": 24,
            "expansion": {
                "span": {
                    "file_name": "tests/session.rs",
                    "line_start": 3022,
                    "column_start": 5,
                    "expansion": null
                }
            }
        }],
    }});
    let nested = json!({"reason": "compiler-message", "message": {
        "level": "warning",
        "code": {"code": "clippy::needless_return"},
        "message": "it is so",
        "spans": [{
            "is_primary": true,
            "file_name": "/rust/library/core/src/macros/mod.rs",
            "line_start": 10,
            "column_start": 1,
            "expansion": {
                "span": {
                    "file_name": "/cargo/registry/serde_json/src/macros.rs",
                    "line_start": 20,
                    "column_start": 1,
                    "expansion": {
                        "span": {
                            "file_name": "src/a.rs",
                            "line_start": 19,
                            "column_start": 9,
                            "expansion": null
                        }
                    }
                }
            }
        }],
    }});
    let external = warning(
        "clippy::needless_return",
        "/cargo/registry/dep/src/lib.rs",
        8,
    );
    let said = format!("{direct}\n{nested}\n{external}\n");
    assert_eq!(
        Lints::verdict(&said, true),
        [
            "warning: clippy::needless_return src/a.rs:19",
            "warning: clippy::cloned_ref_to_slice_refs tests/session.rs:3022",
        ]
    );
}

fn lints_in(dir: &Path, folder: &str) -> (Option<i32>, String, String) {
    let cargo = dir.join("cargo");
    let line = warning("clippy::needless_return", "src/dev.rs", 7);
    program(
        &cargo,
        &format!("#!/bin/sh\necho \"$*\" >> '{0}/said'\ncase \"$*\" in *'--features dev'*) echo '{line}';; esac\nexit 0\n", dir.display()),
    );
    let ran = std::process::Command::new(env!("CARGO_BIN_EXE_prw-dev"))
        .args(["run", "lints", folder])
        .current_dir(dir)
        .env("CARGO", &cargo)
        .output()
        .unwrap();
    (
        ran.status.code(),
        String::from_utf8_lossy(&ran.stdout).into_owned(),
        fs::read_to_string(dir.join("said")).unwrap(),
    )
}

#[test]
fn lints_at_the_repo_root_also_runs_the_dev_clippy_and_fails_on_its_warning() {
    let (code, said, _) = lints_in(&temp("root"), ".");
    assert_eq!(code, Some(1), "{said}");
    assert!(
        said.contains("warning: clippy::needless_return src/dev.rs:7\nlints fail: ."),
        "{said}"
    );
}

#[test]
fn lints_on_a_folder_by_another_name_runs_the_plain_clippy_only() {
    let dir = temp("named");
    let (code, said, ran) = lints_in(&dir, &dir.display().to_string());
    assert_eq!(code, Some(0), "{said}");
    assert_eq!(ran, "clippy --all-targets --message-format=json\n");
}
