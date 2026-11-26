#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Github(#[from] prw_core::GithubError),
    #[error(transparent)]
    Checkouts(#[from] prw_core::CheckoutsError),
    #[error(transparent)]
    CoreGit(#[from] prw_core::GitError),
    #[error("{0}")]
    Git(String),
    #[error("{0}")]
    Stored(String),
    #[error("no JSON: {0}")]
    NoJson(#[source] serde_json::Error),
    #[error("{0}")]
    Refused(String),
    #[error("{0}")]
    Unsaved(String),
}

impl From<prw_core::wire::Failure> for Error {
    fn from(failure: prw_core::wire::Failure) -> Error {
        Error::Stored(failure.line)
    }
}
