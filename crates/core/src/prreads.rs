use std::time::Duration;

use serde_json::Value;

use crate::github::{CommitAuthor, Facts, MergedReview, PrState, Standing, Thread};
use crate::process::Failed;
use crate::GithubError;
use prw_types::commitsha::CommitSha;
use prw_types::gitlogin::GitLogin;
use prw_types::prkey::PrNumber;
use prw_types::settings::Repo;

#[cfg_attr(any(test, feature = "mocks"), mockall::automock)]
pub trait PrReads: Send + Sync {
    fn commits(&self, repo: &Repo, number: PrNumber) -> Result<Vec<CommitAuthor>, GithubError>;
    fn facts(&self, repo: &Repo, number: PrNumber) -> Result<Facts, GithubError>;
    fn standing(&self, repo: &Repo, number: PrNumber, id: &str) -> Result<Standing, GithubError>;
    fn review_off(&self, repo: &Repo, number: PrNumber, id: &str) -> bool;
    fn reviews(&self, repo: &Repo, number: PrNumber) -> Result<Vec<Value>, GithubError>;
    fn nodes(&self, repo: &Repo, number: PrNumber) -> Result<Value, GithubError>;
    fn compare(
        &self,
        repo: &Repo,
        number: PrNumber,
        from: &CommitSha,
        to: &CommitSha,
    ) -> Result<String, GithubError>;
    fn state(&self, repo: &Repo, number: PrNumber) -> PrState;
    fn threads(&self, repo: &Repo, number: PrNumber) -> Result<Vec<Thread>, GithubError>;
    fn view(&self, repo: &Repo, number: PrNumber, fields: &str) -> Result<Value, GithubError>;
    fn diff(&self, repo: &Repo, number: PrNumber) -> Result<String, GithubError>;
    fn conversation(&self, repo: &Repo, number: PrNumber) -> Result<Vec<Value>, GithubError>;
    fn line_comments(&self, repo: &Repo, number: PrNumber) -> Result<Vec<Value>, GithubError>;
    fn files(&self, repo: &Repo, number: PrNumber) -> Result<Vec<String>, GithubError>;
    fn thread_starter(&self, repo: &Repo, thread: &str) -> Result<Option<GitLogin>, GithubError>;
    fn comment_author(&self, repo: &Repo, id: &str) -> Result<Option<GitLogin>, GithubError>;
    fn review_thread(&self, repo: &Repo, thread: &str) -> Result<Value, GithubError>;
    fn pr_fields(&self, repo: &Repo, number: PrNumber, fields: &str) -> Result<Value, GithubError>;
    fn job_log(&self, repo: &Repo, id: &str) -> Result<String, GithubError>;
    fn failed_runs(&self, repo: &Repo, head: &CommitSha) -> Result<Vec<String>, GithubError>;
    fn merged_reviews(&self, repo: &Repo, since: &str) -> Result<Vec<MergedReview>, GithubError>;
    fn failed_checks(&self, repo: &Repo, commit: &str) -> Result<u64, GithubError>;
    fn check_runs(&self, repo: &Repo, commit: &str) -> Result<String, GithubError>;
    fn open_numbers(&self, repo: &Repo, limit: Duration) -> Result<String, Failed>;
    fn pr_batch(&self, repo: &Repo, query: &str, limit: Duration) -> Result<String, Failed>;
    fn my_teams(&self, repo: &Repo) -> Result<Vec<String>, GithubError>;
    fn branch_tip(&self, repo: &Repo, branch: &str, limit: Duration) -> Result<String, Failed>;
    fn compare_heads(
        &self,
        repo: &Repo,
        tip: &str,
        head: &str,
        limit: Duration,
    ) -> Result<String, Failed>;
}
