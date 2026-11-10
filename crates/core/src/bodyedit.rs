//! The mark of a PR description edit: the guard leaves it when it lets a fix session run `gh pr edit`, and the word
//! that closes a finding about the description asks for it. One file per worktree, named after it.
use std::fs;
use std::path::{Path, PathBuf};

use crate::checkouts;
use crate::prkey::PrKey;

fn mark_of(state_dir: &Path, worktree: &str) -> PathBuf {
    state_dir.join("bodyedits").join(worktree)
}

fn mark_of_number(state_dir: &Path, number: &str) -> PathBuf {
    mark_of(state_dir, &format!("pr-{number}"))
}

fn write_mark(file: PathBuf) {
    if let Some(folder) = file.parent() {
        let _ = fs::create_dir_all(folder);
    }
    let _ = fs::write(file, "edited\n");
}

/// A session working in `worktree` edited the description or the title of PR `number` (as `gh pr edit` was told it).
/// The mark is kept under both, so a session working outside the PR's own worktree is still found by the PR.
pub fn mark(state_dir: &Path, worktree: &Path, number: Option<&str>) {
    if let Some(name) = worktree.file_name().and_then(|name| name.to_str()) {
        write_mark(mark_of(state_dir, name));
    }
    if let Some(number) = number {
        write_mark(mark_of_number(state_dir, number));
    }
}

fn worktree_name(state_dir: &Path, repo: &str, number: u64) -> String {
    let worktree = checkouts::worktree(state_dir, &PrKey::new(repo, number));
    worktree
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default()
        .to_string()
}

/// Whether the PR's fix session edited the description since the last `clear`.
pub fn edited(state_dir: &Path, repo: &str, number: u64) -> bool {
    mark_of(state_dir, &worktree_name(state_dir, repo, number)).is_file()
        || mark_of_number(state_dir, &number.to_string()).is_file()
}

/// The edit is used up: the findings it closed are closed.
pub fn clear(state_dir: &Path, repo: &str, number: u64) {
    let _ = fs::remove_file(mark_of(state_dir, &worktree_name(state_dir, repo, number)));
    let _ = fs::remove_file(mark_of_number(state_dir, &number.to_string()));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_edit_from_a_folder_outside_the_prs_worktree_is_found_by_the_pr_number() {
        let home = std::env::temp_dir().join(format!("prw-bodyedit-{}", std::process::id()));
        mark(&home, Path::new("/somewhere/ORD-028-orders"), Some("146"));
        assert!(edited(&home, "team-repo", 146));
        assert!(!edited(&home, "team-repo", 147));
        clear(&home, "team-repo", 146);
        assert!(!edited(&home, "team-repo", 146));
        let _ = fs::remove_dir_all(&home);
    }
}
