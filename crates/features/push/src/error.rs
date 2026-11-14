//! What a push, a reply or a checkout could not do (the pattern: `crates/features/firstrun/src/error.rs`).

/// Why a push, the re-read of a thread, a reply's post or a checkout did not go.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// What gh or GitHub answered through the core.
    #[error(transparent)]
    Github(#[from] prw_core::GithubError),
    #[error(transparent)]
    Checkouts(#[from] prw_core::CheckoutsError),
    #[error(transparent)]
    CoreGit(#[from] prw_core::GitError),
    /// What git said: its last words.
    #[error("{0}")]
    Git(String),
    /// A kept row's refusal, with the words it had.
    #[error("{0}")]
    Stored(String),
    #[error("no JSON: {0}")]
    NoJson(#[source] serde_json::Error),
    /// A push the remote refused: git's words.
    #[error("{0}")]
    Refused(String),
    /// A checkout that holds unsaved changes: the words say which.
    #[error("{0}")]
    Unsaved(String),
}

impl From<prw_core::wire::Failure> for Error {
    fn from(failure: prw_core::wire::Failure) -> Error {
        Error::Stored(failure.line)
    }
}
