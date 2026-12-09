use std::time::Duration;

use crate::githost::remotepr::Talk;
use crate::githost::{
    CheckRun, CommitAuthor, Compared, Detail, Facts, HostComment, HostReview, LineComment,
    MergedReview, Posted, PrState, Standing, Summary, Thread, ThreadTalk,
};
use crate::HostError;
use prw_types::commitsha::CommitSha;
use prw_types::gitlogin::GitLogin;
use prw_types::prkey::PrNumber;
use prw_types::settings::Repo;

#[cfg_attr(any(test, feature = "mocks"), mockall::automock)]
pub trait PrReads: Send + Sync {
    fn commits(&self, repo: &Repo, number: PrNumber) -> Result<Vec<CommitAuthor>, HostError>;
    fn facts(&self, repo: &Repo, number: PrNumber) -> Result<Facts, HostError>;
    fn standing(&self, repo: &Repo, number: PrNumber, id: &str) -> Result<Standing, HostError>;
    fn review_off(&self, repo: &Repo, number: PrNumber, id: &str) -> bool;
    fn reviews(&self, repo: &Repo, number: PrNumber) -> Result<Vec<HostReview>, HostError>;
    fn posted(&self, repo: &Repo, number: PrNumber) -> Result<Posted, HostError>;
    fn compare(
        &self,
        repo: &Repo,
        number: PrNumber,
        from: &CommitSha,
        to: &CommitSha,
    ) -> Result<String, HostError>;
    fn state(&self, repo: &Repo, number: PrNumber) -> PrState;
    fn threads(&self, repo: &Repo, number: PrNumber) -> Result<Vec<Thread>, HostError>;
    fn summary(&self, repo: &Repo, number: PrNumber) -> Result<Summary, HostError>;
    fn detail(&self, repo: &Repo, number: PrNumber) -> Result<Detail, HostError>;
    fn diff(&self, repo: &Repo, number: PrNumber) -> Result<String, HostError>;
    fn conversation(&self, repo: &Repo, number: PrNumber) -> Result<Vec<HostComment>, HostError>;
    fn line_comments(&self, repo: &Repo, number: PrNumber) -> Result<Vec<LineComment>, HostError>;
    fn files(&self, repo: &Repo, number: PrNumber) -> Result<Vec<String>, HostError>;
    fn thread_starter(&self, repo: &Repo, thread: &str) -> Result<Option<GitLogin>, HostError>;
    fn comment_author(&self, repo: &Repo, id: &str) -> Result<Option<GitLogin>, HostError>;
    fn thread_talk(&self, repo: &Repo, thread: &str) -> Result<Option<ThreadTalk>, HostError>;
    fn job_log(&self, repo: &Repo, id: &str) -> Result<String, HostError>;
    fn failed_runs(&self, repo: &Repo, head: &CommitSha) -> Result<Vec<String>, HostError>;
    fn merged_reviews(&self, repo: &Repo, since: &str) -> Result<Vec<MergedReview>, HostError>;
    fn failed_checks(&self, repo: &Repo, commit: &str) -> Result<u64, HostError>;
    fn check_runs(&self, repo: &Repo, commit: &str) -> Result<Vec<CheckRun>, HostError>;
    fn my_teams(&self, repo: &Repo) -> Result<Vec<String>, HostError>;
    fn talk(&self, repo: &Repo, number: PrNumber) -> Result<Talk, HostError>;
    fn behind(
        &self,
        repo: &Repo,
        tip: &str,
        head: &str,
        limit: Duration,
    ) -> Result<Compared, HostError>;
}
