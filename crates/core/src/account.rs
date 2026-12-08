use crate::github::Unread;
use crate::process::Failed;
use crate::GithubError;
use prw_types::gitlogin::GitLogin;
use prw_types::reposlug::RepoSlug;
use serde_json::Value;

#[cfg_attr(any(test, feature = "mocks"), mockall::automock)]
pub trait Account: Send + Sync {
    fn login(&self, host: &str) -> Result<GitLogin, Unread>;
    fn unreadable(&self, host: &str, repo: &RepoSlug) -> Option<Unread>;
    fn quick_login(&self, host: &str) -> Result<Option<GitLogin>, Failed>;
    fn quick_repo(&self, host: &str, repo: &RepoSlug) -> Result<(), Failed>;
    fn signed_in(&self, host: &str) -> bool;
    fn unreachable(&self, host: &str) -> bool;
    fn visible(&self, host: &str) -> Result<String, GithubError>;
    fn searched(
        &self,
        host: &str,
        query: &str,
        fields: &[&'static str],
    ) -> Result<String, GithubError>;
    fn searched_prs(&self, host: &str, query: &str) -> Result<Vec<Value>, GithubError>;
}
