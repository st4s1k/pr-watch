use std::path::Path;

use serde_json::Value;

use crate::githost::Wrote;
use crate::process::Failed;
use crate::HostError;
use prw_types::commitsha::CommitSha;
use prw_types::prkey::PrNumber;
use prw_types::reposlug::RepoSlug;
use prw_types::settings::Repo;
use prw_types::ticketkey::TicketKey;

#[cfg_attr(any(test, feature = "mocks"), mockall::automock)]
pub trait Branches: Send + Sync {
    fn branches_named(&self, repo: &Repo, key: &TicketKey) -> Result<Vec<String>, HostError>;
    fn branches(&self, repo: &Repo) -> Result<Vec<String>, HostError>;
    fn open_prs_on(&self, repo: &Repo, branch: &str) -> Result<Vec<String>, HostError>;
    fn open_prs(&self, repo: &Repo) -> Result<Vec<Value>, HostError>;
    fn open_pr_on(&self, repo: &Repo, branch: &str) -> Result<Option<String>, HostError>;
    fn base_merged(&self, repo: &Repo, branch: &str) -> Result<bool, HostError>;
    fn delete_branch(&self, repo: &Repo, branch: &str) -> Wrote;
    fn create_pr(&self, repo: &Repo, branch: &str, base: &str, title: &str, body: &Path) -> Wrote;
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
    fn release_list(&self, host: &str, repo: &RepoSlug) -> Result<String, HostError>;
    fn latest_release(&self, host: &str, repo: &RepoSlug) -> Result<String, HostError>;
    fn release_list_since(
        &self,
        host: &str,
        repo: &RepoSlug,
        etag: Option<String>,
    ) -> Result<(Option<String>, String), HostError>;
    fn file_since(
        &self,
        host: &str,
        repo: &RepoSlug,
        path: &str,
        etag: Option<String>,
    ) -> Result<(Option<String>, String), HostError>;
    fn download(
        &self,
        host: &str,
        repo: &RepoSlug,
        tag: &str,
        name: &str,
        folder: &Path,
    ) -> Result<(), HostError>;
}
