use crate::github::Unread;
use crate::GithubError;

#[cfg_attr(any(test, feature = "mocks"), mockall::automock)]
pub trait Account: Send + Sync {
    fn login(&self, host: &str) -> Result<String, Unread>;
    fn unreadable(&self, host: &str, repo: &str) -> Option<Unread>;
    fn signed_in(&self, host: &str) -> bool;
    fn unreachable(&self, host: &str) -> bool;
    fn visible(&self, host: &str) -> Result<String, GithubError>;
    fn searched(&self, host: &str, query: &str, date: &str) -> Result<String, GithubError>;
}
