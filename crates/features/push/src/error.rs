#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Github(#[from] prw_core::GithubError),
    #[error(transparent)]
    Checkouts(#[from] prw_store::CheckoutsError),
    #[error(transparent)]
    CoreGit(#[from] prw_core::GitError),
    #[error(transparent)]
    Sessions(#[from] prw_sessions::Error),
    #[error("{0}")]
    Git(String),
    #[error("{0}")]
    Stored(String),
    #[error("{0}")]
    Refused(String),
    #[error("{0}")]
    Unsaved(String),
}

impl From<prw_types::failure::Failure> for Error {
    fn from(failure: prw_types::failure::Failure) -> Error {
        Error::Stored(failure.line)
    }
}

#[cfg(test)]
#[path = "tests/error.rs"]
mod tests;
