use prw_dev::program::Program;
use prw_dev::ship::cargo::{Checks, BOARD_CRATES, BUILT_WITH_BOARD};
use prw_dev::ship::packages::{Packages, DEV_FILTER};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::Command;

fn metadata(dev: &[&str]) -> String {
    let mut packages = vec![json!({"name": "prw-ui", "features": {}})];
    for name in dev {
        packages.push(json!({"name": name, "features": {"dev": ["dep:puffin", "dep:prw-dev"]}}));
    }
    json!({"packages": packages}).to_string()
}

#[test]
fn new_dev_packages_are_found() {
    let found = Packages::of(&metadata(&["prw-window", "prw-app"])).unwrap();
    assert_eq!(found.dev, ["prw-window", "prw-app"]);
    assert_eq!(
        found.dev_clippy().join(" "),
        "clippy -p prw-window -p prw-app --all-targets --features dev --message-format=json"
    );
    assert_eq!(
        found.dev_test().join(" "),
        format!(
            "nextest run --no-fail-fast -p prw-window -p prw-app --features dev -E {DEV_FILTER}"
        )
    );
    assert_eq!(
        found.app_test(&[]).join(" "),
        "nextest run --no-fail-fast -E not package(=codeguard)"
    );
}

fn checks(files: &[&str]) -> Checks {
    let files: Vec<String> = files.iter().map(ToString::to_string).collect();
    Checks::of(&files)
}

fn touched(files: &[&str]) -> Vec<String> {
    checks(files).touched.to_vec()
}

#[test]
fn app_tests_run_only_for_the_changed_crates_and_what_uses_them() {
    let package = |name: &str, dir: &str| json!({"name": name, "manifest_path": format!("/r/{dir}/Cargo.toml"), "features": {"dev": ["dep:prw-dev"]}});
    let metadata = json!({"workspace_root": "/r", "packages": [
        package("ticket-workflow", "crates/ticket-workflow"),
        package("prw-ui", "crates/ui"),
        package("prw-chat", "crates/features/chat"),
    ]});
    let found = Packages::of(&metadata.to_string()).unwrap();
    let narrow = found.app_test(&touched(&[
        "crates/ui/src/lib.rs",
        "crates/features/chat/Cargo.toml",
        "docs/a.md",
    ]));
    assert!(
        narrow.contains(&"--no-tests=pass".to_string()),
        "{narrow:?}"
    );
    assert!(
        narrow
            .last()
            .unwrap()
            .starts_with("(rdeps(=prw-ui) | rdeps(=prw-chat)) & not "),
        "{narrow:?}"
    );
    for wide in [
        &["crates/ui/src/lib.rs", "Cargo.lock"][..],
        &["crates/gone/src/lib.rs"][..],
        &["rust/a.rs"][..],
    ] {
        let args = found.app_test(&touched(wide));
        assert!(args.last().unwrap().starts_with("not "), "{args:?}");
    }
}

#[test]
fn the_apps_nextest_file_runs_every_app_test() {
    let alone = checks(&[".config/nextest.toml"]);
    assert!(alone.app && !alone.is_empty(), "{alone:?}");
    assert!(alone.touched.is_empty(), "{alone:?}");
    let with_a_crate = checks(&["crates/ui/src/lib.rs", ".config/nextest.toml"]);
    assert!(with_a_crate.touched.is_empty(), "{with_a_crate:?}");
}

#[test]
fn a_dev_crates_nextest_file_checks_that_crate_alone() {
    for dir in ["dev/cargo-slot", "dev/ticketboard/crates/ticketboard"] {
        let found = checks(&[&format!("{dir}/.config/nextest.toml")]);
        assert_eq!(found.crates, [dir]);
        assert!(!found.app && !found.guard && !found.devboard, "{found:?}");
    }
    let board = checks(&["dev/board-window/.config/nextest.toml"]);
    assert!(board.devboard && !board.app && !board.guard, "{board:?}");
    assert_eq!(board.crates, ["dev/board-window"]);
}

#[test]
fn a_file_that_only_looks_like_a_nextest_file_starts_no_check() {
    for path in [
        "docs/a.md",
        ".config/other.toml",
        ".config/nextest.toml.bak",
        "docs/.config/nextest.toml",
        "dev/cargo-slot/README.md",
        "dev/cargo-slot/.config/nextest.toml.bak",
    ] {
        assert!(checks(&[path]).is_empty(), "{path}");
    }
    let in_a_crate = checks(&["crates/ui/.config/nextest.toml.bak"]);
    assert_eq!(in_a_crate, checks(&["crates/ui/README.md"]));
}

fn manifests(root: &Path, manifest: &str) -> Vec<Value> {
    let out = Command::new(Program::cargo_of_env())
        .args(["metadata", "--no-deps", "--format-version=1", "--offline"])
        .args(["--manifest-path", manifest])
        .current_dir(root)
        .output()
        .unwrap();
    let json: Value = serde_json::from_slice(&out.stdout).unwrap();
    json["packages"].as_array().unwrap().clone()
}

#[test]
fn the_crates_that_make_the_devboard_tests_run_are_the_ones_it_depends_on() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap();
    let known: BTreeMap<String, Value> = manifests(root, "Cargo.toml")
        .into_iter()
        .map(|p| {
            let dir = Path::new(p["manifest_path"].as_str().unwrap())
                .parent()
                .unwrap();
            (dir.display().to_string(), p)
        })
        .collect();
    let mut next = manifests(root, "dev/board-window/Cargo.toml");
    let mut found = BTreeSet::new();
    while let Some(package) = next.pop() {
        for dep in package["dependencies"].as_array().unwrap() {
            let Some(dir) = dep["path"].as_str().filter(|_| dep["kind"].is_null()) else {
                continue;
            };
            let inside = Path::new(dir).strip_prefix(root).unwrap();
            if found.insert(inside.display().to_string()) {
                next.push(known[dir].clone());
            }
        }
    }
    let listed: BTreeSet<String> = BOARD_CRATES.iter().map(ToString::to_string).collect();
    assert_eq!(listed, found);
}

#[test]
fn the_app_crates_that_build_with_the_devboard_are_the_ones_that_depend_on_it() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap();
    let board = root.join("dev/board-window");
    let found: BTreeSet<String> = manifests(root, "Cargo.toml")
        .into_iter()
        .filter(|package| {
            package["dependencies"]
                .as_array()
                .unwrap()
                .iter()
                .any(|dep| {
                    dep["path"]
                        .as_str()
                        .is_some_and(|dir| Path::new(dir) == board)
                })
        })
        .map(|package| {
            let manifest = Path::new(package["manifest_path"].as_str().unwrap());
            let dir = manifest.parent().unwrap().strip_prefix(root).unwrap();
            dir.display().to_string()
        })
        .collect();
    let listed: BTreeSet<String> = BUILT_WITH_BOARD.iter().map(ToString::to_string).collect();
    assert_eq!(listed, found);
}

#[test]
fn one_dev_package_is_tested_alone() {
    let found = Packages::of(&metadata(&["prw-window"])).unwrap();
    assert_eq!(
        found.dev_test().join(" "),
        format!("nextest run --no-fail-fast -p prw-window --features dev -E {DEV_FILTER}")
    );
}

#[test]
fn no_metadata_means_the_old_names() {
    assert_eq!(Packages::of("nonsense"), None);
    assert_eq!(
        Packages::default().dev_clippy().join(" "),
        "clippy -p prw-app -p prw-window --all-targets --features dev --message-format=json"
    );
}

#[test]
fn dev_test_filter_selects_only_dev_tests() {
    let args = Packages::default().dev_test();
    let pos = args
        .iter()
        .position(|arg| arg == "-E")
        .expect("dev_test must pass -E filter");
    assert_eq!(args[pos + 1], DEV_FILTER);
    assert!(DEV_FILTER.contains("package(=prw-app)"), "{DEV_FILTER}");
    assert!(DEV_FILTER.contains("binary(=pr-watch-app)"), "{DEV_FILTER}");
    assert!(DEV_FILTER.contains("package(=prw-window)"), "{DEV_FILTER}");
    assert!(
        DEV_FILTER.contains("devchat|devpanes|profile|uikit|windowhosts"),
        "{DEV_FILTER}"
    );
    assert!(
        DEV_FILTER.contains("not (package(=prw-app) | package(=prw-window))"),
        "{DEV_FILTER}"
    );
}

#[test]
fn touched_test_maps_changed_crates_and_skills_and_skips_wide_and_codeguard() {
    let package = |name: &str, dir: &str| json!({"name": name, "manifest_path": format!("/r/{dir}/Cargo.toml"), "features": {"dev": ["dep:prw-dev"]}});
    let metadata = json!({"workspace_root": "/r", "packages": [
        package("prw-pr", "crates/features/pr"),
        package("prw-ui", "crates/ui"),
        package("prw-guard", "crates/features/guard"),
        package("codeguard", "crates/codeguard"),
    ]});
    let found = Packages::of(&metadata.to_string()).unwrap();

    let direct = found
        .touched_test(
            &touched(&[
                "crates/features/pr/src/lib.rs",
                "crates/ui/src/kit.rs",
                "crates/codeguard/tests/code.rs",
            ]),
            false,
        )
        .expect("direct touched crates");
    assert_eq!(
        direct,
        [
            "nextest",
            "run",
            "--no-fail-fast",
            "--no-tests=pass",
            "-E",
            "package(=prw-pr) | package(=prw-ui)",
        ]
    );

    let skills_only = checks(&["skills-prw/pr-review/SKILL.md"]);
    assert!(
        skills_only.skills.is_changed() && !skills_only.is_empty(),
        "{skills_only:?}"
    );
    assert_eq!(
        found.touched_test(&skills_only.touched, skills_only.skills.is_changed()),
        Some(vec![
            "nextest".into(),
            "run".into(),
            "--no-fail-fast".into(),
            "--no-tests=pass".into(),
            "-E".into(),
            "package(=prw-guard)".into(),
        ])
    );

    let both_guard_and_skills = checks(&[
        "crates/features/guard/src/lib.rs",
        "skills-prw/pr-review/SKILL.md",
    ]);
    assert_eq!(
        found
            .touched_test(
                &both_guard_and_skills.touched,
                both_guard_and_skills.skills.is_changed(),
            )
            .unwrap()
            .last()
            .map(String::as_str),
        Some("package(=prw-guard)")
    );

    assert_eq!(found.touched_test(&[], false), None);
    assert_eq!(found.touched_test(&touched(&["Cargo.lock"]), false), None);
    assert_eq!(
        found.touched_test(&touched(&["crates/codeguard/tests/code.rs"]), false),
        None
    );
    let every = Checks::of_changed(None);
    assert_eq!(
        found.touched_test(&every.touched, every.skills.is_changed()),
        None
    );
}
