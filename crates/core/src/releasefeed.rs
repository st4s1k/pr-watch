use std::path::Path;

use crate::HostError;
use prw_types::reposlug::RepoSlug;

#[cfg_attr(any(test, feature = "mocks"), mockall::automock)]
pub trait ReleaseFeed: Send + Sync {
    fn list(&self, host: &str, repo: &RepoSlug) -> Result<String, HostError>;
    fn latest(&self, host: &str, repo: &RepoSlug) -> Result<String, HostError>;
    fn list_since(
        &self,
        host: &str,
        repo: &RepoSlug,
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
