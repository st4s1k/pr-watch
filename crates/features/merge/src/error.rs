//! What the merge crate's asks could not do (the pattern: `crates/features/firstrun/src/error.rs`).

/// Why a reviewer ask, the read of reviewers or a check session's start did not go.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// What gh or GitHub answered through the core.
    #[error("{0}")]
    Core(#[from] prw_core::Error),
    #[error("{0}")]
    NotAKey(#[from] prw_core::prkey::NotAKey),
    /// A checkout's refusal, with the words it had.
    #[error("{0}")]
    Stored(String),
    /// What the sessions crate said, a `String` until it is converted.
    #[error("{0}")]
    Sessions(String),
    /// GitHub gave no answer to a write.
    #[error("{0}")]
    NoAnswer(String),
}

impl From<prw_core::wire::Failure> for Error {
    fn from(failure: prw_core::wire::Failure) -> Error {
        Error::Stored(failure.line)
    }
}
