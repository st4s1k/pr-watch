//! What the merge crate's asks could not do (the pattern: `crates/features/firstrun/src/error.rs`).

/// Why a reviewer ask, the read of reviewers or a check session's start did not go.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// What gh or GitHub answered through the core.
    #[error(transparent)]
    Github(#[from] prw_core::GithubError),
    #[error("{0}")]
    NotAKey(#[from] prw_core::prkey::NotAKey),
    /// A checkout's refusal, with the words it had.
    #[error("{0}")]
    Stored(String),
    /// What the sessions crate said.
    #[error("{0}")]
    Sessions(#[from] prw_sessions::Error),
    /// GitHub gave no answer to a write.
    #[error("{0}")]
    NoAnswer(String),
}

impl From<prw_core::wire::Failure> for Error {
    fn from(failure: prw_core::wire::Failure) -> Error {
        Error::Stored(failure.line)
    }
}
