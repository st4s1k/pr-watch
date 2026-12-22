#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Github(#[from] prw_core::HostError),
    #[error(transparent)]
    Checkouts(#[from] prw_store::CheckoutsError),
    #[error(transparent)]
    CoreGit(#[from] prw_core::GitError),
    #[error("{0}")]
    Git(String),
    #[error("{0}")]
    Stored(String),
    #[error("{0}")]
    Sessions(#[from] prw_sessions::Error),
    #[error("{0}")]
    Push(#[from] prw_push::Error),
    #[error("{0}")]
    Held(String),
    #[error("{id} holds {key}")]
    HeldBy { id: String, key: String },
    #[error("its head is not fetched")]
    NotFetched,
    #[error("the rebase did not end")]
    NotEnded,
    #[error("{nice} conflicts with main, and its conflict session did not start: {why}")]
    NoConflictSession { nice: String, why: Box<Error> },
    #[error("{key}: no conflict session: {why}")]
    NoSession { key: String, why: Box<Error> },
    #[error("its solved conflict is not pushed yet: {0}")]
    NotPushed(String),
    #[error("{key}: {why}")]
    OfPr { key: String, why: Box<Error> },
}

impl From<prw_types::failure::Failure> for Error {
    fn from(failure: prw_types::failure::Failure) -> Error {
        Error::Stored(failure.line)
    }
}

#[cfg(test)]
#[path = "tests/error.rs"]
mod tests;
