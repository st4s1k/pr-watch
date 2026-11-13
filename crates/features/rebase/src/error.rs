//! What a rebase, a conflict session's start or a trial merge could not do (the pattern:
//! `crates/features/firstrun/src/error.rs`).

/// Why a rebase, a conflict session's start, a trial merge or a skip check did not go.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// What gh or GitHub answered through the core.
    #[error("{0}")]
    Core(#[from] prw_core::Error),
    /// What git said, a `String` until the core's git is converted.
    #[error("{0}")]
    Git(String),
    /// A kept row's refusal, with the words it had.
    #[error("{0}")]
    Stored(String),
    /// What the sessions crate said, a `String` until it is converted.
    #[error("{0}")]
    Sessions(String),
    #[error("{0}")]
    Push(#[from] prw_push::Error),
    /// Who holds the PR, in the words of `owner::held`.
    #[error("{0}")]
    Held(String),
    #[error("{id} holds {key}")]
    HeldBy { id: String, key: String },
    #[error("its head is not fetched")]
    NotFetched,
    #[error("the rebase did not end")]
    NotEnded,
    /// A press found a clash and the conflict session did not start.
    #[error("{nice} conflicts with main, and its conflict session did not start: {why}")]
    NoConflictSession { nice: String, why: Box<Error> },
    /// A check found a clash and the conflict session did not start.
    #[error("{key}: no conflict session: {why}")]
    NoSession { key: String, why: Box<Error> },
}

impl From<prw_core::wire::Failure> for Error {
    fn from(failure: prw_core::wire::Failure) -> Error {
        Error::Stored(failure.line)
    }
}
