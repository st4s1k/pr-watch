use std::path::{Path, PathBuf};

pub use crate::process::Failed;
use crate::GitError;
use prw_types::commitsha::CommitSha;

mod aside;
mod files;
mod onlyhere;
mod ownwork;
mod setaside;
pub use aside::Aside;
pub use files::Files;
pub use onlyhere::OnlyHere;
pub use ownwork::OwnWork;
pub use setaside::SetAside;

#[cfg_attr(any(test, feature = "mocks"), mockall::automock)]
pub trait Git: Send + Sync {
    fn head(&self, dir: &Path) -> Result<CommitSha, Failed>;
    fn resolve(&self, dir: &Path, name: &str) -> Option<CommitSha>;
    fn tree_of(&self, dir: &Path, commit: &str) -> Result<String, Failed>;
    fn has_commit(&self, dir: &Path, sha: &CommitSha) -> bool;
    fn missing(&self, dir: &Path, shas: &[CommitSha]) -> Result<Vec<CommitSha>, Failed>;
    fn is_ancestor(&self, dir: &Path, old: &str, new: &str) -> bool;
    fn merge_base(&self, dir: &Path, one: &str, two: &str) -> Result<CommitSha, Failed>;
    fn fork_point(&self, dir: &Path, branch: &str) -> Result<Option<CommitSha>, Failed>;
    fn staged(&self, dir: &Path) -> Result<bool, Failed>;
    fn unsaved(&self, dir: &Path) -> Result<bool, Failed>;
    fn clean(&self, dir: &Path) -> bool;
    fn tracks(&self, dir: &Path, name: &str) -> bool;
    fn files(&self, dir: &Path, which: Files) -> Result<Vec<String>, Failed>;
    fn has_merge(&self, dir: &Path, base: &str, head: &str) -> Result<bool, Failed>;
    fn changed(&self, dir: &Path, base: &str, head: &str) -> Result<Vec<String>, Failed>;
    fn cherry(
        &self,
        dir: &Path,
        upstream: &str,
        head: &str,
        limit: &str,
    ) -> Result<Vec<String>, Failed>;
    fn range_diff(
        &self,
        dir: &Path,
        old_base: &str,
        old_head: &str,
        new_base: &str,
        new_head: &str,
    ) -> Result<String, Failed>;
    fn line_diff(&self, dir: &Path, old: &str, new: &str, path: &str) -> Result<String, Failed>;
    fn diff_range(&self, dir: &Path, old: &str, new: &str) -> Result<String, Failed>;
    fn diff_working(&self, dir: &Path, against: &str) -> Result<String, Failed>;
    fn path_diff(&self, dir: &Path, old: &str, new: &str, path: &str) -> Result<String, Failed>;
    fn merge_tree(
        &self,
        dir: &Path,
        ours: &str,
        theirs: &str,
    ) -> Result<(String, Vec<String>), Failed>;
    fn show(&self, dir: &Path, rev: &str, path: &str) -> Result<String, Failed>;
    fn save(&self, dir: &Path, rev: &str, path: &str, file: &Path) -> Result<(), Failed>;
    fn log(
        &self,
        dir: &Path,
        rev: &str,
        count: usize,
        path: Option<String>,
    ) -> Result<String, Failed>;
    fn grep(
        &self,
        dir: &Path,
        rev: &str,
        pattern: &str,
        path: Option<String>,
    ) -> Result<String, Failed>;
    fn commit_lines(&self, dir: &Path, base: &str, head: &str) -> Result<Vec<String>, Failed>;
    fn commits_between(&self, dir: &Path, from: &str, to: &str) -> Result<Vec<CommitSha>, Failed>;
    fn count(&self, dir: &Path, from: &str, to: &str) -> Result<u32, Failed>;
    fn worktrees(&self, dir: &Path) -> Result<Vec<(PathBuf, Option<String>)>, Failed>;
    fn rebasing(&self, dir: &Path) -> bool;
    fn rebase_open(&self, dir: &Path) -> Result<bool, Failed>;
    fn rebasing_from(&self, dir: &Path) -> Option<String>;
    fn rebasing_branches(&self, dir: &Path) -> Result<Vec<String>, Failed>;
    fn merges(&self, dir: &Path, base: &str, head: &str) -> Result<bool, GitError>;
    fn default_branch(&self, dir: &Path) -> String;
    fn amend(&self, dir: &Path, message: Option<String>) -> Result<(), Failed>;
    fn message(&self, dir: &Path, rev: &str) -> Result<String, Failed>;
    fn push_leased(&self, dir: &Path, branch: &str, read: &CommitSha) -> Result<(), Failed>;
    fn remote_head(&self, dir: &Path, branch: &str) -> Result<Option<CommitSha>, Failed>;
    fn fetch(&self, dir: &Path, refs: &[String]) -> Result<(), Failed>;
    fn fetch_branch(&self, dir: &Path, branch: &str) -> Result<(), Failed>;
    fn reset_keep(&self, dir: &Path, sha: &CommitSha) -> bool;
    fn move_branch(&self, dir: &Path, branch: &str, new: &CommitSha, old: &CommitSha) -> bool;
    fn write_tree(&self, dir: &Path) -> Result<String, Failed>;
    fn rebase_abort(&self, dir: &Path) -> Result<(), Failed>;
    fn rebase_onto(&self, dir: &Path, upstream: &str, since: Option<String>) -> Result<(), Failed>;
    fn rebase_continue(&self, dir: &Path) -> Result<(), Failed>;
    fn detach(&self, dir: &Path, target: &str) -> Result<(), Failed>;
    fn force_detach(&self, dir: &Path, target: &str) -> Result<(), Failed>;
    fn add_worktree(&self, dir: &Path, at: &Path, target: &str) -> Result<(), Failed>;
    fn remove_worktree(&self, dir: &Path, at: &Path) -> Result<(), Failed>;
    fn drop_clean_worktree(&self, dir: &Path, at: &Path) -> Result<(), Failed>;
    fn unpushed(&self, dir: &Path) -> Result<bool, Failed>;
    fn unbranched(&self, dir: &Path) -> Result<bool, Failed>;
    fn merge_file(&self, mine: &Path, base: &Path, new: &Path) -> Result<String, Failed>;
    fn prune_worktrees(&self, dir: &Path);
    fn repair_worktrees(&self, dir: &Path) -> Result<(), Failed>;
    fn set_aside(&self, dir: &Path, what: SetAside) -> Result<Option<Aside>, Failed>;
    fn bring_back(&self, dir: &Path, aside: &Aside, with_index: bool) -> Result<(), Failed>;
    fn stashes(&self, dir: &Path) -> Result<Vec<(Aside, String)>, Failed>;
    fn drop_stash(&self, dir: &Path, aside: &Aside) -> Result<(), Failed>;
    fn reset_hard(&self, dir: &Path) -> Result<(), Failed>;
    fn remove_untracked(&self, dir: &Path) -> Result<(), Failed>;
    fn add_all(&self, dir: &Path) -> Result<(), Failed>;
    fn top_level(&self, dir: &Path) -> Option<PathBuf>;
    fn current_branch(&self, dir: &Path) -> Option<String>;
    fn remote_url(&self, dir: &Path) -> Option<String>;
    fn expanded_url(&self, dir: &Path) -> Option<String>;
    fn newest_tag(&self, dir: &Path) -> Option<String>;
    fn tags_merged(&self, dir: &Path, into: &str) -> Result<Vec<String>, Failed>;
    fn remotes(&self, dir: &Path) -> Result<Vec<String>, Failed>;
    fn upstream_branch(&self, dir: &Path) -> Result<String, Failed>;
    fn head_remote(&self, dir: &Path) -> Option<String>;
    fn fetch_from(&self, dir: &Path, remote: &str, refs: &[String]) -> Result<(), Failed>;
    fn titles(
        &self,
        dir: &Path,
        from: &str,
        to: &str,
        most: usize,
    ) -> Result<Vec<(String, String)>, Failed>;
    fn merge_ff(&self, dir: &Path, target: &str) -> Result<(), Failed>;
    fn restore(&self, dir: &Path, paths: &[String]) -> Result<(), Failed>;
    fn prefix(&self, dir: &Path) -> Result<String, Failed>;
    fn origin_symrefs(&self, dir: &Path) -> Result<String, Failed>;
    fn fetch_ref(&self, dir: &Path, branch: &str) -> Result<(), Failed>;
    fn ls_tree(&self, dir: &Path, tree: &str) -> Result<Vec<(String, bool)>, Failed>;
    fn diff_paths(
        &self,
        dir: &Path,
        old: &str,
        new: &str,
        paths: &[String],
    ) -> Result<String, Failed>;
    fn grep_at(
        &self,
        dir: &Path,
        words: &[String],
        rev: Option<String>,
        paths: &[String],
    ) -> Result<(bool, String), Failed>;
    fn object_kind(&self, dir: &Path, object: &str) -> Result<String, Failed>;
    fn fetch_prune(&self, dir: &Path) -> Result<(), Failed>;
    fn checkout_branch(&self, dir: &Path, branch: &str, target: &str) -> Result<(), Failed>;
    fn commit_file(&self, dir: &Path, message: &Path) -> Result<(), Failed>;
    fn push_branch(&self, dir: &Path, branch: &str) -> Result<(), Failed>;
    fn intent_to_add(&self, dir: &Path) -> Result<Vec<String>, Failed>;
    fn unstage_paths(&self, dir: &Path, paths: &[String]) -> Result<(), Failed>;
    fn add_intent(&self, dir: &Path, paths: &[String]) -> Result<(), Failed>;
    fn short_sha(&self, dir: &Path, rev: &str) -> Result<CommitSha, Failed>;
    fn reset_hard_to(&self, dir: &Path, rev: &str) -> Result<(), Failed>;
    fn cherry_ahead(&self, dir: &Path, upstream: &str) -> Result<bool, Failed>;
}

pub fn not_removed(failed: Failed) -> String {
    format!("git would not remove it ({})", said(failed))
}

pub fn said(failed: Failed) -> String {
    match failed {
        Failed::TimedOut => "git took too long".into(),
        Failed::Halted(words) | Failed::Reach { why: words, .. } | Failed::Said(words) => words,
    }
}
