use crate::{FirstPrError, InstructionsError, WorkError};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("pr-watch.db: {0}")]
    Db(#[from] prw_store::store::SqlError),
    #[error("{0} {1}; send it again {until}", until = .1.until())]
    Waits(String, prw_sessions::wait::Wait),
    #[error("{step}: {why}")]
    Io {
        step: &'static str,
        why: std::io::Error,
    },
    #[error("{step}: {why}")]
    Json {
        step: &'static str,
        why: serde_json::Error,
    },
    #[error(transparent)]
    Github(#[from] prw_core::HostError),
    #[error(transparent)]
    Store(#[from] prw_store::StoreError),
    #[error(transparent)]
    Settings(#[from] prw_types::SettingsError),
    #[error(transparent)]
    Client(#[from] prw_core::session::ClientError),
    #[error(transparent)]
    Turn(#[from] prw_core::TurnError),
    #[error("{0}")]
    Sessions(#[from] prw_sessions::Error),
    #[error(transparent)]
    Instructions(#[from] InstructionsError),
    #[error(transparent)]
    Work(#[from] WorkError),
    #[error(transparent)]
    FirstPr(#[from] FirstPrError),
    #[error("{0}")]
    NotAKey(#[from] prw_types::prkey::NotAKey),
    #[error("{0}")]
    Stored(String),
    #[error("{}", crate::ticket::STALE)]
    Stale,
    #[error("{0} is no Jira key")]
    NoJiraKey(String),
    #[error("{0} is not among your tickets: the check reads Jira")]
    NotAmongYours(String),
    #[error("no session of PR Watch works on {0}")]
    NoSessionWorks(String),
    #[error("{key} has no question {id}")]
    NoQuestion { key: String, id: String },
    #[error("An answer is 1 to {} characters", crate::others::Others::LONGEST)]
    AnswerLength,
    #[error("{0}")]
    Usage(&'static str),
    #[error("{0}")]
    Refused(String),
}

impl From<prw_types::failure::Failure> for Error {
    fn from(failure: prw_types::failure::Failure) -> Self {
        Self::Stored(failure.line)
    }
}

impl From<Error> for String {
    fn from(why: Error) -> String {
        why.to_string()
    }
}

#[cfg(test)]
#[path = "tests/error.rs"]
mod tests;
