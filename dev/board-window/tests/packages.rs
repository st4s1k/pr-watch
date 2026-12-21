use prw_dev::program::Program;
use prw_dev::ship::cargo::{Checks, BOARD_CRATES, BUILT_WITH_BOARD};
use prw_dev::ship::packages::{Packages, DEV_FILTER};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::Command;

fn metadata(guard: &str, dev: &[&str]) -> String {
    let mut packages = vec![
        json!({"name": guard, "targets": [{"name": "testsuite"}], "features": {"dev": ["dep:prw-dev"]}}),
        json!({"name": "prw-ui", "targets": [{"name": "all"}], "features": {}}),
    ];
    for name in dev {
        packages.push(json!({"name": name, "targets": [], "features": {"dev": ["dep:puffin", "dep:prw-dev"]}}));
    }
    json!({"packages": packages}).to_string()
}

#[test]
fn a_renamed_guard_and_new_dev_packages_are_found() {
    let found = Packages::of(&metadata("ticket-workflow", &["prw-window", "prw-app"])).unwrap();
    assert_eq!(found.guard, "ticket-workflow");
    assert_eq!(found.dev, ["ticket-workflow", "prw-window", "prw-app"]);
    assert_eq!(
        found.dev_clippy().join(" "),
        "clippy -p ticket-workflow -p prw-window -p prw-app --all-targets --features dev --message-format=json"
    );
    assert_eq!(
        found.dev_test().join(" "),
        format!(
            "nextest run --no-fail-fast -p prw-window -p prw-app --features dev -E {DEV_FILTER}"
        )
    );
    assert_eq!(
        found.guard_test("test(/^code::/)").join(" "),
        "nextest run --no-fail-fast -p ticket-workflow -E test(/^code::/)"
    );
    assert!(found
        .app_test(&[])
        .join(" ")
        .contains("package(=ticket-workflow) & test(/^code::/)"));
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
    let package = |name: &str, dir: &str| json!({"name": name, "manifest_path": format!("/r/{dir}/Cargo.toml"), "targets": [{"name": if name == "ticket-workflow" { "testsuite" } else { "all" }}], "features": {"dev": ["dep:prw-dev"]}});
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
            .starts_with("(rdeps(=prw-ui) | rdeps(=prw-chat)) & not ("),
        "{narrow:?}"
    );
    for wide in [
        &["crates/ui/src/lib.rs", "Cargo.lock"][..],
        &["crates/gone/src/lib.rs"][..],
        &["rust/a.rs"][..],
    ] {
        let args = found.app_test(&touched(wide));
        assert!(args.last().unwrap().starts_with("not ("), "{args:?}");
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
fn today_s_tree_keeps_prw_and_prw_window() {
    let found = Packages::of(&metadata("prw", &["prw-window"])).unwrap();
    assert_eq!(found.guard, "prw");
    assert_eq!(
        found.dev_test().join(" "),
        format!("nextest run --no-fail-fast -p prw-window --features dev -E {DEV_FILTER}")
    );
    assert_eq!(
        found,
        Packages::of(&metadata("prw", &["prw-window"])).unwrap()
    );
}

#[test]
fn no_metadata_means_the_old_names() {
    assert_eq!(Packages::of("nonsense"), None);
    assert_eq!(Packages::default().guard, "ticket-workflow");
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
