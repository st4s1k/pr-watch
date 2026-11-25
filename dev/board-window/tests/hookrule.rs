// Two rules of the files a session is told to run. Git's: every tracked file that starts with #! is executable there, so a
// session's shell runs it by its path. And the prompts': none names a forwarder that is gone (run-queue.sh, setup.sh, check.sh).
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

// On 2026-10-08 a bug build ran a script by its path, as its prompt said, and got "permission denied": the file was 100644
// in git since its first commit. It was runner/ts/tests/bypath.test.mjs
#[test]
fn every_tracked_script_is_executable_in_git() {
    let dev = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let mut git = Command::new("git");
    for (key, _) in std::env::vars().filter(|(key, _)| key.starts_with("GIT_")) {
        git.env_remove(key); // a check run from a git hook has git's own index
    }
    let listing = git
        .arg("-C")
        .arg(dev)
        .args(["ls-files", "-s", "."])
        .output()
        .unwrap();
    let listing = String::from_utf8_lossy(&listing.stdout).into_owned();
    let modes: Vec<(&str, &str)> = listing
        .lines()
        .filter_map(|line| Some((line.split_once('\t')?.1, line.split_once(' ')?.0)))
        .collect();
    let script = |path: &str| fs::read(dev.join(path)).is_ok_and(|text| text.starts_with(b"#!"));
    let plain: Vec<&str> = modes
        .iter()
        .filter(|(path, mode)| *mode != "100755" && script(path))
        .map(|(path, _)| *path)
        .collect();
    assert!(plain.is_empty(), "these start with #! but are not 100755 in git (git update-index --chmod=+x them): {plain:?}");
}

/// The text files of one kind under dev/: `runner/*.md`, `agents/*.md`, or `skills/<name>/SKILL.md`
fn pages(dev: &Path, folder: &str) -> Vec<PathBuf> {
    let inside = fs::read_dir(dev.join(folder))
        .unwrap()
        .filter_map(|entry| Some(entry.ok()?.path()));
    inside
        .map(|path| {
            if path.is_dir() {
                path.join("SKILL.md")
            } else {
                path
            }
        })
        .filter(|path| path.extension().is_some_and(|ext| ext == "md") && path.is_file())
        .collect()
}

// A session told to run a file that is gone loses its step: every prompt, skill and agent names `prw-dev run`
#[test]
fn no_prompt_names_a_forwarder() {
    let dev = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let all: Vec<PathBuf> = ["runner", "skills", "agents"]
        .iter()
        .flat_map(|folder| pages(dev, folder))
        .collect();
    assert!(
        all.len() > 4,
        "the prompts, skills and agents were not found: {all:?}"
    );
    let old = ["run-queue.sh", "dev/setup.sh", "devboard/check.sh"];
    let named: Vec<String> = all
        .iter()
        .filter(|page| {
            old.iter()
                .any(|name| fs::read_to_string(page).unwrap().contains(name))
        })
        .map(|page| page.display().to_string())
        .collect();
    assert!(named.is_empty(), "these still name a forwarder: {named:?}");
}
