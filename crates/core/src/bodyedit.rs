//! The mark of a PR description edit: the guard leaves it when it lets a fix session run `gh pr edit`, and the word
//! that closes a finding about the description asks for it. One file per worktree, named after it.
use std::fs;
use std::path::{Path, PathBuf};

use crate::checkouts;

fn mark_of(state_dir: &Path, worktree: &str) -> PathBuf {
    state_dir.join("bodyedits").join(worktree)
}

/// A session working in `worktree` edited the description or the title.
pub fn mark(state_dir: &Path, worktree: &Path) {
    let Some(name) = worktree.file_name().and_then(|name| name.to_str()) else {
        return;
    };
    let file = mark_of(state_dir, name);
    if let Some(folder) = file.parent() {
        let _ = fs::create_dir_all(folder);
    }
    let _ = fs::write(file, "edited\n");
}

fn worktree_name(state_dir: &Path, repo: &str, number: u64) -> String {
    let worktree = checkouts::worktree(state_dir, repo, number);
    worktree
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default()
        .to_string()
}

/// Whether the PR's fix session edited the description since the last `clear`.
pub fn edited(state_dir: &Path, repo: &str, number: u64) -> bool {
    mark_of(state_dir, &worktree_name(state_dir, repo, number)).is_file()
}

/// The edit is used up: the findings it closed are closed.
pub fn clear(state_dir: &Path, repo: &str, number: u64) {
    let _ = fs::remove_file(mark_of(state_dir, &worktree_name(state_dir, repo, number)));
}
