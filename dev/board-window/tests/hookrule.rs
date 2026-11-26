use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[test]
fn every_tracked_script_is_executable_in_git() {
    let dev = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let mut git = Command::new("git");
    for (key, _) in std::env::vars().filter(|(key, _)| key.starts_with("GIT_")) {
        git.env_remove(key);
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
    let script = |path: &str| {
        fs::read(dev.join(path))
            .is_ok_and(|text| text.starts_with(b"#!") && !text.starts_with(b"#!["))
    };
    let plain: Vec<&str> = modes
        .iter()
        .filter(|(path, mode)| *mode != "100755" && script(path))
        .map(|(path, _)| *path)
        .collect();
    assert!(plain.is_empty(), "these start with #! but are not 100755 in git (git update-index --chmod=+x them): {plain:?}");
}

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
