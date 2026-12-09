use crate::githost::{EndedPr, Unread, VisibleRepo};
use crate::process::Failed;
use crate::HostError;
use prw_types::gitlogin::GitLogin;
use prw_types::reposlug::RepoSlug;

#[cfg_attr(any(test, feature = "mocks"), mockall::automock)]
pub trait Account: Send + Sync {
    fn login(&self, host: &str) -> Result<GitLogin, Unread>;
    fn unreadable(&self, host: &str, repo: &RepoSlug) -> Option<Unread>;
    fn quick_login(&self, host: &str) -> Result<Option<GitLogin>, Failed>;
    fn quick_repo(&self, host: &str, repo: &RepoSlug) -> Result<(), Failed>;
    fn signed_in(&self, host: &str) -> bool;
    fn unreachable(&self, host: &str) -> bool;
    fn visible(&self, host: &str) -> Result<Vec<VisibleRepo>, HostError>;
    fn my_ended(&self, host: &str, since: Option<String>) -> Result<Vec<EndedPr>, HostError>;
}
