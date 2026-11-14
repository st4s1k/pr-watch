//! What making and pushing a ticket's first PR could not do.

/// Why a ticket's first PR was not committed, pushed or opened.
#[derive(Debug, thiserror::Error)]
pub enum FirstPrError {
    /// What gh or GitHub answered through the core.
    #[error(transparent)]
    Github(#[from] prw_core::GithubError),
    /// The core's answer when GitHub did not say whether a write landed: the same words and "say the word again".
    #[error("{0}: say the word again")]
    TryAgain(prw_core::GithubError),
    /// What git said: its last words.
    #[error("{0}")]
    Git(String),
    #[error(transparent)]
    CoreGit(#[from] prw_core::GitError),
    /// A sentence said in one place, that no caller acts on.
    #[error("{0}")]
    Refused(String),
}

impl From<prw_core::git::Failed> for FirstPrError {
    fn from(failed: prw_core::git::Failed) -> Self {
        Self::Git(prw_core::git::said(failed))
    }
}
