#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Github(#[from] prw_core::HostError),
    #[error("{0}")]
    NotAKey(#[from] prw_types::prkey::NotAKey),
    #[error("{0}")]
    Stored(String),
    #[error("{0}")]
    Sessions(#[from] prw_sessions::Error),
    #[error("{0}")]
    NoAnswer(String),
    #[error("the steps ticked by hand on {0} could not be read")]
    TicksUnread(String),
}

impl Error {
    pub fn gate_hold(&self) -> Option<&prw_sessions::Held> {
        match self {
            Self::Sessions(why) => why.gate_hold(),
            Self::Github(_)
            | Self::NotAKey(_)
            | Self::Stored(_)
            | Self::NoAnswer(_)
            | Self::TicksUnread(_) => None,
        }
    }
}

impl From<prw_types::failure::Failure> for Error {
    fn from(failure: prw_types::failure::Failure) -> Error {
        Error::Stored(failure.line)
    }
}

#[cfg(test)]
#[path = "tests/error.rs"]
mod tests;
