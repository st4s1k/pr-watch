use crate::github::{Edit, Inline, MergeMethod, ReviewEvent, Wrote};
use crate::GithubError;
use prw_types::commitsha::CommitSha;
use prw_types::gitlogin::GitLogin;
use prw_types::prkey::PrNumber;
use prw_types::settings::Repo;

#[cfg_attr(any(test, feature = "mocks"), mockall::automock)]
pub trait PrWrites: Send + Sync {
    fn note(&self, repo: &Repo, number: PrNumber, body: &str) -> Wrote;
    fn comment(&self, repo: &Repo, number: PrNumber, body: &str) -> Wrote;
    fn comment_open(&self, repo: &Repo, number: PrNumber, body: &str) -> Wrote;
    fn comment_once(&self, repo: &Repo, number: PrNumber, body: &str) -> Wrote;
    fn reply(&self, repo: &Repo, number: PrNumber, thread: &str, body: &str) -> Wrote;
    fn edit(&self, repo: &Repo, number: PrNumber, edit: &Edit) -> Wrote;
    fn set_base(&self, repo: &Repo, number: PrNumber, base: &str) -> Wrote;
    fn approve(&self, repo: &Repo, number: PrNumber, head: &CommitSha) -> Wrote;
    fn review(
        &self,
        repo: &Repo,
        number: PrNumber,
        event: ReviewEvent,
        head: &CommitSha,
        body: &str,
        inline: &[Inline],
    ) -> Wrote;
    fn edit_review(&self, repo: &Repo, number: PrNumber, id: &str, body: &str) -> Wrote;
    fn dismiss(&self, repo: &Repo, number: PrNumber, id: &str, message: &str) -> Wrote;
    fn hide_review(&self, repo: &Repo, number: PrNumber, id: &str) -> Wrote;
    fn fold_notes_after_merge(&self, repo: &Repo, number: PrNumber) -> Result<(), GithubError>;
    fn fold_old_reviews(
        &self,
        repo: &Repo,
        number: PrNumber,
        lock: &str,
    ) -> Result<(), GithubError>;
    fn ready(&self, repo: &Repo, number: PrNumber) -> Wrote;
    fn merge(&self, repo: &Repo, number: PrNumber, method: MergeMethod, head: &CommitSha) -> Wrote;
    fn request_reviewers(&self, repo: &Repo, number: PrNumber, logins: &[GitLogin]) -> Wrote;
    fn remove_reviewers(&self, repo: &Repo, number: PrNumber, logins: &[GitLogin]) -> Wrote;
    fn minimize(&self, repo: &Repo, node: &str) -> Wrote;
    fn delete_comment(&self, repo: &Repo, id: &str) -> Wrote;
    fn edit_comment(&self, repo: &Repo, id: &str, body: &str) -> Wrote;
    fn edit_inline(&self, repo: &Repo, id: &str, body: &str) -> Wrote;
    fn resolve(&self, repo: &Repo, thread: &str) -> Wrote;
    fn rerun_failed(&self, repo: &Repo, run: &str) -> Wrote;
}
