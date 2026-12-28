#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Github(#[from] prw_core::HostError),
    #[error(transparent)]
    Config(#[from] prw_core::ConfigError),
    #[error("{0}")]
    Sessions(#[from] prw_sessions::Error),
    #[error("{0}")]
    NotAKey(#[from] prw_types::prkey::NotAKey),
    #[error("{0}")]
    Stored(String),
    #[error("{0:?}")]
    Jira(prw_core::jira::Fail),
    #[error("{0}")]
    Refused(String),
}

impl Error {
    pub fn gate_hold(&self) -> Option<&prw_sessions::Held> {
        match self {
            Self::Sessions(why) => why.gate_hold(),
            Self::Github(_)
            | Self::Config(_)
            | Self::NotAKey(_)
            | Self::Stored(_)
            | Self::Jira(_)
            | Self::Refused(_) => None,
        }
    }
}

impl From<prw_types::failure::Failure> for Error {
    fn from(failure: prw_types::failure::Failure) -> Self {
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
