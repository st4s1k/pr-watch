#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    NotAKey(#[from] prw_core::prkey::NotAKey),
    #[error("{0}")]
    Stored(String),
    #[error("{0}")]
    Sessions(#[from] prw_sessions::Error),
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

#[cfg(test)]
#[path = "tests/error.rs"]
mod tests;
