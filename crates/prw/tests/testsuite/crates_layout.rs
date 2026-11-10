//! The usual Rust layout (the maintainer, 2026-11-06 12:46): `Cargo.toml` and `Cargo.lock` at the repo's root, the
//! parts under `crates/`. No file outside `crates/` names the old `rust/` folder as a path, and `cargo metadata` at
//! the root lists the five parts.
use std::path::{Path, PathBuf};
use std::process::Command;

/// What was under `rust/`: a path that starts with one of these after `rust/` is the old layout.
const OLD_PARTS: &[&str] = &[
    "prw", "features", "core", "host", "testkit", "Cargo", "target", ".config",
];

/// Files that keep the old name on purpose: the released notes are history, and the sweep deletes the build files an
/// old worktree still holds under it.
const HISTORY: &[&str] = &[
    "CHANGELOG.md",
    "dev/board-window/src/cmds/targetsweep/mod.rs",
];

/// Names kept on purpose, as "<file>: <old path>": the target sweep deletes the `rust/target` that worktrees older
/// than the move still hold.
const LEFTOVERS: &[&str] = &["dev/board-window/src/cmds/targetsweep/mod.rs: rust/target"];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn tracked() -> Vec<String> {
    let listed = Command::new("git")
        .arg("-C")
        .arg(root())
        .args(["ls-files", "-z"])
        .output()
        .expect("git runs");
    assert!(listed.status.success(), "git ls-files failed");
    String::from_utf8(listed.stdout)
        .unwrap()
        .split('\0')
        .filter(|path| !path.is_empty() && root().join(path).is_file())
        .map(String::from)
        .collect()
}

/// The old paths in a text: `rust/<part>` that is not the tail of a longer path (`rust-fix/rust/target`).
fn old_paths(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    for (at, _) in text.match_indices("rust/") {
        let before = text[..at].chars().next_back();
        if before.is_some_and(|c| c.is_alphanumeric() || "_./-".contains(c)) {
            continue;
        }
        let after = &text[at + 5..];
        if let Some(part) = OLD_PARTS.iter().find(|part| after.starts_with(**part)) {
            found.push(format!("rust/{part}"));
        }
    }
    found
}

#[test]
fn no_file_outside_crates_names_the_old_rust_folder() {
    let mut named = Vec::new();
    for path in tracked() {
        if path.starts_with("crates/") || HISTORY.contains(&path.as_str()) {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(root().join(&path)) else {
            continue;
        };
        for old in old_paths(&text) {
            named.push(format!("{path}: {old}"));
        }
    }
    named.retain(|name| !LEFTOVERS.contains(&name.as_str()));
    assert!(
        named.is_empty(),
        "{} names of the old rust/ folder (it is crates/ now), first: {:?}",
        named.len(),
        &named[..named.len().min(10)]
    );
}

#[test]
fn the_old_rust_folder_has_no_tracked_file() {
    let old: Vec<String> = tracked()
        .into_iter()
        .filter(|path| path.starts_with("rust/"))
        .collect();
    assert!(
        old.is_empty(),
        "rust/ is back: {:?}",
        &old[..old.len().min(10)]
    );
}

#[test]
fn cargo_metadata_at_the_root_lists_the_five_parts() {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let out = Command::new(cargo)
        .current_dir(root())
        .args([
            "metadata",
            "--no-deps",
            "--format-version",
            "1",
            "--offline",
        ])
        .output()
        .expect("cargo runs");
    assert!(
        out.status.success(),
        "cargo metadata failed at the root: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let meta: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let top = std::fs::canonicalize(root()).unwrap();
    assert_eq!(
        std::fs::canonicalize(meta["workspace_root"].as_str().unwrap()).unwrap(),
        top,
        "the workspace is at the root"
    );
    let folders: Vec<String> = meta["packages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|package| {
            let manifest = PathBuf::from(package["manifest_path"].as_str().unwrap());
            let folder = std::fs::canonicalize(manifest.parent().unwrap()).unwrap();
            folder
                .strip_prefix(&top)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/")
        })
        .collect();
    for part in ["crates/core", "crates/host", "crates/prw", "crates/testkit"] {
        assert!(
            folders.iter().any(|folder| folder == part),
            "{part} is missing: {folders:?}"
        );
    }
    assert!(
        folders
            .iter()
            .any(|folder| folder.starts_with("crates/features/")),
        "no crate under crates/features/: {folders:?}"
    );
    let stray: Vec<&String> = folders
        .iter()
        .filter(|folder| !folder.starts_with("crates/"))
        .collect();
    assert!(stray.is_empty(), "crates outside crates/: {stray:?}");
}

#[test]
fn a_planted_old_path_is_found() {
    assert_eq!(
        old_paths("see rust/features/pr, `rust/prw/tests`, rust-fix/rust/target and dev/queue/rust/ and crates/prw"),
        ["rust/features", "rust/prw"]
    );
}
