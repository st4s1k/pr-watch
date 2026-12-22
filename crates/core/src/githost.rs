mod check;
mod checkrun;
mod commitauthor;
mod compared;
mod detail;
mod edit;
mod endedpr;
mod facts;
mod filechange;
mod headref;
mod hostcomment;
mod hostreview;
mod inline;
mod keyed;
mod linecomment;
mod mainruns;
mod mergedreview;
mod mergemethod;
mod note;
mod openpr;
mod outdated;
mod page;
mod post;
mod posted;
mod prbatch;
mod prsign;
mod prstate;
mod remark;
pub mod remotepr;
mod repodocument;
mod repoprobe;
mod reviewevent;
mod runfilter;
mod runjob;
mod signinrefused;
mod standing;
mod summary;
mod thread;
mod threadtalk;
mod unread;
mod verdict;
mod visiblerepo;
mod workflowrun;
mod wrote;

pub use check::Check;
pub use checkrun::CheckRun;
pub use commitauthor::CommitAuthor;
pub use compared::Compared;
pub use detail::Detail;
pub use edit::Edit;
pub use endedpr::EndedPr;
pub use facts::Facts;
pub use filechange::FileChange;
pub use headref::{BranchCommit, HeadRef};
pub use hostcomment::HostComment;
pub use hostreview::HostReview;
pub use inline::Inline;
pub use keyed::Keyed;
pub use linecomment::LineComment;
pub use mainruns::MainRuns;
pub use mergedreview::MergedReview;
pub use mergemethod::MergeMethod;
pub use note::Note;
pub use openpr::OpenPr;
pub use outdated::Outdated;
pub use page::Page;
pub use post::Post;
pub use posted::Posted;
pub use prbatch::PrBatch;
pub use prsign::{CommentSign, ContextSign, MainRunsSign, PrSign, ReviewSign, ThreadSign};
pub use prstate::PrState;
pub use remark::Remark;
pub use repodocument::RepoDocument;
pub use repoprobe::RepoProbe;
pub use reviewevent::ReviewEvent;
pub use runfilter::RunFilter;
pub use runjob::RunJob;
pub use signinrefused::SignInRefused;
pub use standing::Standing;
pub use summary::Summary;
pub use thread::Thread;
pub use threadtalk::ThreadTalk;
pub use unread::Unread;
pub use verdict::Verdict;
pub use visiblerepo::VisibleRepo;
pub use workflowrun::WorkflowRun;
pub use wrote::{Why, Wrote};

use std::path::Path;
use std::time::Duration;

use crate::process::Failed;
use crate::tokens::TokenPlace;
use crate::HostError;
use prw_types::commitsha::CommitSha;
use prw_types::gitlogin::GitLogin;
use prw_types::prkey::PrNumber;
use prw_types::reposlug::RepoSlug;
use prw_types::settings::Repo;
use prw_types::ticketkey::TicketKey;
use remotepr::Talk;

pub const CALL_LIMIT: Duration = Duration::from_secs(60);

#[cfg_attr(any(test, feature = "mocks"), mockall::automock)]
pub trait GitHost: Send + Sync {
    fn commits(&self, repo: &Repo, number: PrNumber) -> Result<Vec<CommitAuthor>, HostError>;
    fn facts(&self, repo: &Repo, number: PrNumber) -> Result<Facts, HostError>;
    fn standing(&self, repo: &Repo, number: PrNumber, id: &str) -> Result<Standing, HostError>;
    fn review_off(&self, repo: &Repo, number: PrNumber, id: &str) -> bool;
    fn compare(
        &self,
        repo: &Repo,
        number: PrNumber,
        from: &CommitSha,
        to: &CommitSha,
    ) -> Result<String, HostError>;
    fn state(&self, repo: &Repo, number: PrNumber) -> PrState;
    fn threads(&self, repo: &Repo, number: PrNumber) -> Result<Vec<Thread>, HostError>;
    fn diff(&self, repo: &Repo, number: PrNumber) -> Result<String, HostError>;
    fn files(&self, repo: &Repo, number: PrNumber) -> Result<Vec<String>, HostError>;
    fn thread_starter(&self, repo: &Repo, thread: &str) -> Result<Option<GitLogin>, HostError>;
    fn comment_author(&self, repo: &Repo, id: &str) -> Result<Option<GitLogin>, HostError>;
    fn job_log(&self, repo: &Repo, id: &str) -> Result<String, HostError>;
    fn failed_runs(&self, repo: &Repo, head: &CommitSha) -> Result<Vec<String>, HostError>;
    fn merged_reviews(&self, repo: &Repo, since: &str) -> Result<Vec<MergedReview>, HostError>;
    fn failed_checks(&self, repo: &Repo, commit: &str) -> Result<u64, HostError>;
    fn my_teams(&self, repo: &Repo) -> Result<Vec<String>, HostError>;
    fn open_numbers(&self, repo: &Repo, limit: Duration) -> Result<Vec<PrNumber>, HostError>;
    fn repo_document(
        &self,
        repo: &Repo,
        numbers: &[PrNumber],
        ticket_keys: &[TicketKey],
        limit: Duration,
    ) -> Result<RepoDocument, HostError>;
    fn repo_probe(
        &self,
        repo: &Repo,
        numbers: &[PrNumber],
        merged: &[PrNumber],
        limit: Duration,
    ) -> Result<RepoProbe, HostError>;
    fn prs(&self, repo: &Repo, numbers: &[PrNumber], limit: Duration)
        -> Result<PrBatch, HostError>;
    fn branch_tips(
        &self,
        repo: &Repo,
        names: &[String],
        limit: Duration,
    ) -> Result<Vec<Keyed<String, CommitSha>>, HostError>;
    fn behind(
        &self,
        repo: &Repo,
        tip: &str,
        head: &str,
        limit: Duration,
    ) -> Result<Compared, HostError>;
    fn talk(&self, repo: &Repo, number: PrNumber) -> Result<Talk, HostError>;
    fn reviews(&self, repo: &Repo, number: PrNumber) -> Result<Vec<HostReview>, HostError>;
    fn conversation(&self, repo: &Repo, number: PrNumber) -> Result<Vec<HostComment>, HostError>;
    fn line_comments(&self, repo: &Repo, number: PrNumber) -> Result<Vec<LineComment>, HostError>;
    fn posted(&self, repo: &Repo, number: PrNumber) -> Result<Posted, HostError>;
    fn summary(&self, repo: &Repo, number: PrNumber) -> Result<Summary, HostError>;
    fn detail(&self, repo: &Repo, number: PrNumber) -> Result<Detail, HostError>;
    fn thread_talk(&self, repo: &Repo, thread: &str) -> Result<Option<ThreadTalk>, HostError>;
    fn check_runs(&self, repo: &Repo, commit: &str) -> Result<Vec<CheckRun>, HostError>;
    fn open_prs(&self, repo: &Repo) -> Result<Vec<OpenPr>, HostError>;
    fn search_prs(
        &self,
        repo: &Repo,
        state: &str,
        search: Option<String>,
    ) -> Result<Vec<OpenPr>, HostError>;
    fn workflow_runs(&self, repo: &Repo, filter: &RunFilter)
        -> Result<Vec<WorkflowRun>, HostError>;
    fn run_jobs(
        &self,
        repo: &Repo,
        run: &str,
        attempt: Option<u32>,
    ) -> Result<Vec<RunJob>, HostError>;
    fn repo_comments(&self, repo: &Repo, page: u32) -> Result<Vec<LineComment>, HostError>;
    fn visible(&self, host: &str) -> Result<Vec<VisibleRepo>, HostError>;
    fn my_ended(&self, host: &str, since: Option<String>) -> Result<Vec<EndedPr>, HostError>;

    fn note(&self, repo: &Repo, number: PrNumber, body: &str) -> Wrote;
    fn comment(&self, repo: &Repo, number: PrNumber, body: &str) -> Wrote;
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
    fn fold_notes_after_merge(&self, repo: &Repo, number: PrNumber) -> Result<(), HostError>;
    fn fold_old_reviews(&self, repo: &Repo, number: PrNumber, lock: &str) -> Result<(), HostError>;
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

    fn branches_named(&self, repo: &Repo, key: &TicketKey) -> Result<Vec<String>, HostError>;
    fn branches(&self, repo: &Repo, keys: &[TicketKey]) -> Result<Vec<String>, HostError>;
    fn branches_within(
        &self,
        repo: &Repo,
        keys: &[TicketKey],
        limit: Duration,
    ) -> Result<Vec<String>, HostError>;
    fn open_prs_on(&self, repo: &Repo, branch: &str) -> Result<Vec<String>, HostError>;
    fn open_pr_on(&self, repo: &Repo, branch: &str) -> Result<Option<String>, HostError>;
    fn base_merged(&self, repo: &Repo, branch: &str) -> Result<bool, HostError>;
    fn delete_branch(&self, repo: &Repo, branch: &str) -> Wrote;
    fn create_pr(
        &self,
        repo: &Repo,
        branch: &str,
        base: &str,
        title: &str,
        body: &Path,
        draft: bool,
    ) -> Wrote;
    fn merged_under(
        &self,
        repo: &Repo,
        branch: &str,
        default: &str,
    ) -> Result<Option<(PrNumber, CommitSha)>, HostError>;
    fn merged_into(
        &self,
        repo: &Repo,
        default: &str,
    ) -> Result<Vec<(PrNumber, CommitSha)>, HostError>;
    fn code_holds(&self, repo: &Repo, name: &str) -> Result<bool, HostError>;
    fn clone_repo(&self, repo: &Repo, target: &str) -> Result<(), Failed>;
    fn file_since(
        &self,
        host: &str,
        repo: &RepoSlug,
        path: &str,
        etag: Option<String>,
    ) -> Result<(Option<String>, String), HostError>;

    fn login(&self, host: &str) -> Result<GitLogin, Unread>;
    fn unreadable(&self, host: &str, repo: &RepoSlug) -> Option<Unread>;
    fn quick_login(&self, host: &str) -> Result<Option<GitLogin>, Failed>;
    fn quick_repo(&self, host: &str, repo: &RepoSlug) -> Result<(), Failed>;
    fn signed_in(&self, host: &str) -> bool;
    fn unreachable(&self, host: &str) -> bool;
    fn sign_in(&self, host: &str, token: &str) -> Result<GitLogin, SignInRefused>;
    fn credential(&self, host: &str) -> Option<String>;
    fn token_place(&self, host: &str) -> TokenPlace;
    fn token_page(&self, host: &str, note: &str) -> String;
}
