//! The old Python app stays gone (the maintainer, 2026-11-02: "The Python goes"): no tracked `.py` file outside the
//! kept list, no `skills/` folder, no script in `bin/` but the two the release uses, and no build, check or document
//! that names a deleted file. `dev/` and `plugins/` are other plans'.
use std::path::{Path, PathBuf};
use std::process::Command;

/// Python files that may stay outside `dev/`: none. A file that must stay is named here with its reason.
const KEPT_PYTHON: &[&str] = &[];

/// What `bin/` keeps: the app's build and the release cut. Both are shell for now (the dev tools' scripts move to Rust
/// in their own plan); the built `prw` and the session host are not tracked.
const KEPT_BIN: &[&str] = &["bin/build-app.sh", "bin/release.sh"];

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
        .filter(|path| !path.is_empty() && root().join(path).exists())
        .map(String::from)
        .collect()
}

/// The tracked files of the app itself: `dev/` (the dev tools) and `plugins/` are left out.
fn the_app() -> Vec<String> {
    tracked()
        .into_iter()
        .filter(|path| !path.starts_with("dev/") && !path.starts_with("plugins/"))
        .collect()
}

fn first(list: &[String]) -> &[String] {
    &list[..list.len().min(10)]
}

#[test]
fn no_python_file_of_the_old_app_is_left() {
    let left: Vec<String> = the_app()
        .into_iter()
        .filter(|path| path.ends_with(".py") && !KEPT_PYTHON.contains(&path.as_str()))
        .collect();
    assert!(
        left.is_empty(),
        "{} Python files are back (the old app is gone; its rules live in Rust): {:?}",
        left.len(),
        first(&left)
    );
}

#[test]
fn there_is_one_skills_folder_skills_prw() {
    let old: Vec<String> = tracked()
        .into_iter()
        .filter(|path| path.starts_with("skills/"))
        .collect();
    assert!(old.is_empty(), "skills/ is back: {:?}", first(&old));
    assert!(
        root().join("skills-prw/prw-pr-review/SKILL.md").is_file(),
        "skills-prw/ holds the shipped skills"
    );
}

#[test]
fn bin_keeps_only_the_build_and_the_release_cut() {
    let strays: Vec<String> = the_app()
        .into_iter()
        .filter(|path| path.starts_with("bin/") && !KEPT_BIN.contains(&path.as_str()))
        .collect();
    assert!(
        strays.is_empty(),
        "{} files in bin/ beyond what it keeps: {:?}",
        strays.len(),
        first(&strays)
    );
}

/// The words of a file that name a Python file, the old test runner or the old installers.
fn names_a_deleted_file(text: &str) -> Vec<String> {
    text.split(|c: char| !(c.is_alphanumeric() || "/._-".contains(c)))
        .map(|word| word.trim_matches('.'))
        .filter(|word| {
            (word.ends_with(".py") && !word.starts_with("dev/"))
                || ["tests/run.sh", "install.sh", "uninstall.sh"].contains(word)
        })
        .map(String::from)
        .collect()
}

#[test]
fn no_build_check_or_document_names_a_deleted_file() {
    let mut named = Vec::new();
    for path in the_app() {
        let in_scope = path == "README.md"
            || path.starts_with("docs/")
            || path.starts_with(".github/")
            || path == "bin/build-app.sh"
            || path == "bin/release.sh";
        if !in_scope || !(path.ends_with(".md") || path.ends_with(".sh") || path.ends_with(".yml"))
        {
            continue;
        }
        let text = std::fs::read_to_string(root().join(&path)).unwrap_or_default();
        for word in names_a_deleted_file(&text) {
            named.push(format!("{path}: {word}"));
        }
    }
    assert!(
        named.is_empty(),
        "{} names of deleted files, first: {:?}",
        named.len(),
        first(&named)
    );
}

#[test]
fn a_planted_name_is_found() {
    assert_eq!(
        names_a_deleted_file("Run `tests/run.sh` or bin/prwatch.py, not dev/pictures/shoot.py."),
        ["tests/run.sh", "bin/prwatch.py"]
    );
}
