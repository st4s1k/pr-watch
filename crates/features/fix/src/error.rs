//! What a fix session's start, a nudge or a card's thread could not do (the pattern:
//! `crates/features/firstrun/src/error.rs`).

/// Why a fix session did not start, a nudge did not go or a card's thread could not be read.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    NotAKey(#[from] prw_core::prkey::NotAKey),
    /// A kept row's refusal, with the words it had.
    #[error("{0}")]
    Stored(String),
    /// What the sessions crate said, a `String` until it is converted.
    #[error("{0}")]
    Sessions(String),
    #[error("which PR?")]
    NoPr,
    #[error("{0} is not one of your open PRs")]
    NotYours(String),
}

impl From<prw_core::wire::Failure> for Error {
    fn from(failure: prw_core::wire::Failure) -> Error {
        Error::Stored(failure.line)
    }
}
