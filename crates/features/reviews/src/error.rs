//! What a review job could not do (DECISIONS "Errors are typed inside a crate and carried with context at the edge").
//! The pattern is `crates/features/firstrun/src/error.rs`; each message is the words people read.

/// What the reviews crate could not do.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// What gh or GitHub answered through the core.
    #[error("{0}")]
    Core(#[from] prw_core::Error),
    #[error("{0}")]
    Sessions(#[from] prw_sessions::Error),
    #[error("{0}")]
    NotAKey(#[from] prw_core::prkey::NotAKey),
    /// What the keep said, as the words of a failure.
    #[error("{0}")]
    Stored(String),
    /// What Jira answered: its failure as it is shown today.
    #[error("{0:?}")]
    Jira(prw_core::jira::Fail),
    /// What the core said as a plain line (the settings), a `String` until the core converts it.
    #[error("{0}")]
    CoreSaid(String),
    /// A sentence said in one place, that no caller acts on.
    #[error("{0}")]
    Refused(String),
}

impl From<prw_core::wire::Failure> for Error {
    fn from(failure: prw_core::wire::Failure) -> Self {
        Self::Stored(failure.line)
    }
}

impl From<&str> for Error {
    fn from(words: &str) -> Self {
        Self::Refused(words.into())
    }
}

impl From<Error> for String {
    fn from(error: Error) -> Self {
        error.to_string()
    }
}

#[cfg(test)]
#[path = "tests/error.rs"]
mod tests;
