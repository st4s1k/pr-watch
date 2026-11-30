use crate::github::{Edit, Inline, MergeMethod, ReviewEvent, Wrote};
use crate::settings::Repo;
use crate::GithubError;

#[cfg_attr(any(test, feature = "mocks"), mockall::automock)]
pub trait PrWrites: Send + Sync {
    fn note(&self, repo: &Repo, number: u64, body: &str) -> Wrote;
    fn comment(&self, repo: &Repo, number: u64, body: &str) -> Wrote;
    fn comment_open(&self, repo: &Repo, number: u64, body: &str) -> Wrote;
    fn comment_once(&self, repo: &Repo, number: u64, body: &str) -> Wrote;
    fn reply(&self, repo: &Repo, number: u64, thread: &str, body: &str) -> Wrote;
    fn edit(&self, repo: &Repo, number: u64, edit: &Edit) -> Wrote;
    fn set_base(&self, repo: &Repo, number: u64, base: &str) -> Wrote;
    fn approve(&self, repo: &Repo, number: u64, head: &str) -> Wrote;
    fn review(
        &self,
        repo: &Repo,
        number: u64,
        event: ReviewEvent,
        head: &str,
        body: &str,
        inline: &[Inline],
    ) -> Wrote;
    fn edit_review(&self, repo: &Repo, number: u64, id: &str, body: &str) -> Wrote;
    fn dismiss(&self, repo: &Repo, number: u64, id: &str, message: &str) -> Wrote;
    fn hide_review(&self, repo: &Repo, number: u64, id: &str) -> Wrote;
    fn fold_notes_after_merge(&self, repo: &Repo, number: u64) -> Result<(), GithubError>;
    fn fold_old_reviews(&self, repo: &Repo, number: u64, lock: &str) -> Result<(), GithubError>;
    fn ready(&self, repo: &Repo, number: u64) -> Wrote;
    fn merge(&self, repo: &Repo, number: u64, method: MergeMethod, head: &str) -> Wrote;
    fn request_reviewers(&self, repo: &Repo, number: u64, logins: &[String]) -> Wrote;
    fn remove_reviewers(&self, repo: &Repo, number: u64, logins: &[String]) -> Wrote;
    fn minimize(&self, repo: &Repo, node: &str) -> Wrote;
    fn delete_comment(&self, repo: &Repo, id: &str) -> Wrote;
    fn edit_comment(&self, repo: &Repo, id: &str, body: &str) -> Wrote;
    fn edit_inline(&self, repo: &Repo, id: &str, body: &str) -> Wrote;
    fn resolve(&self, repo: &Repo, thread: &str) -> Wrote;
    fn rerun_failed(&self, repo: &Repo, run: &str) -> Wrote;
}
