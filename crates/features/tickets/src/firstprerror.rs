#[derive(Debug, thiserror::Error)]
pub enum FirstPrError {
    #[error(transparent)]
    Github(#[from] prw_core::GithubError),
    #[error("{0}: say the word again")]
    TryAgain(prw_core::GithubError),
    #[error("{0}")]
    Git(String),
    #[error(transparent)]
    CoreGit(#[from] prw_core::GitError),
    #[error("{0}")]
    Refused(String),
}

impl From<prw_core::git::Failed> for FirstPrError {
    fn from(failed: prw_core::git::Failed) -> Self {
        Self::Git(prw_core::git::said(failed))
    }
}
