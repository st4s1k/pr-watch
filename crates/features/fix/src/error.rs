use prw_pr::pictureshelf::PictureShelf;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    NotAKey(#[from] prw_types::prkey::NotAKey),
    #[error("{0}")]
    DbFailure(String),
    #[error("{0}")]
    Stored(String),
    #[error("{0}")]
    Sessions(#[from] prw_sessions::Error),
    #[error("which PR?")]
    NoPr,
    #[error("{0} is not one of your open PRs")]
    NotYours(String),
    #[error("{}: {}", .0, PictureShelf::unread("this PR"))]
    Unreadable(String),
}

impl Error {
    pub fn whole_mac(&self) -> bool {
        match self {
            Self::DbFailure(_) => true,
            Self::Sessions(why) => why.whole_mac(),
            Self::NotAKey(_)
            | Self::Stored(_)
            | Self::NoPr
            | Self::NotYours(_)
            | Self::Unreadable(_) => false,
        }
    }

    pub fn gate_hold(&self) -> Option<&prw_sessions::Held> {
        match self {
            Self::Sessions(why) => why.gate_hold(),
            Self::NotAKey(_)
            | Self::DbFailure(_)
            | Self::Stored(_)
            | Self::NoPr
            | Self::NotYours(_)
            | Self::Unreadable(_) => None,
        }
    }

    pub(crate) fn pr_gone(&self) -> bool {
        match self {
            Self::NoPr | Self::NotYours(_) | Self::NotAKey(_) => true,
            Self::Unreadable(_) | Self::DbFailure(_) | Self::Stored(_) | Self::Sessions(_) => false,
        }
    }
}

impl From<prw_types::failure::Failure> for Error {
    fn from(failure: prw_types::failure::Failure) -> Self {
        if failure.store {
            Self::DbFailure(failure.line)
        } else {
            Self::Stored(failure.line)
        }
    }
}

#[cfg(test)]
#[path = "tests/error.rs"]
mod tests;
