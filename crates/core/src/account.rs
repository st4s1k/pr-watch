use crate::gh::Failed;
use crate::github::Unread;
use crate::reposlug::RepoSlug;
use crate::GithubError;

#[cfg_attr(any(test, feature = "mocks"), mockall::automock)]
pub trait Account: Send + Sync {
    fn login(&self, host: &str) -> Result<String, Unread>;
    fn unreadable(&self, host: &str, repo: &RepoSlug) -> Option<Unread>;
    fn quick_login(&self, host: &str) -> Result<String, Failed>;
    fn quick_repo(&self, host: &str, repo: &RepoSlug) -> Result<(), Failed>;
    fn signed_in(&self, host: &str) -> bool;
    fn unreachable(&self, host: &str) -> bool;
    fn visible(&self, host: &str) -> Result<String, GithubError>;
    fn searched(&self, host: &str, query: &str, date: &str) -> Result<String, GithubError>;
}
