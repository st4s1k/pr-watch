//! What a ticket's job could not do (DECISIONS "Errors are typed inside a crate and carried with context at the edge").
//! The pattern is `crates/features/firstrun/src/error.rs`; each message is the words people read. The parts with a job
//! of their own have their enums: your instructions, where a ticket works, a session's asks, the first PR. The words of a cause two
//! parts share (`NotYourRepo`, `NotWritten`) live in `InstructionsError`; the other parts wrap it.
use crate::{FirstPrError, InstructionsError, WorkError};

/// What the tickets crate could not do.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("pr-watch.db: {0}")]
    Db(#[from] rusqlite::Error),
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
    /// What gh or GitHub answered through the core.
    #[error(transparent)]
    Github(#[from] prw_core::GithubError),
    #[error(transparent)]
    Store(#[from] prw_core::StoreError),
    #[error(transparent)]
    Settings(#[from] prw_core::SettingsError),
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
    NotAKey(#[from] prw_core::prkey::NotAKey),
    /// What the keep's notes said, as the words of a failure.
    #[error("{0}")]
    Stored(String),
    /// What the ticket's version said: the page shows an old one, serve answers 409.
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
    /// A fixed `usage: prw ...` line.
    #[error("{0}")]
    Usage(&'static str),
    /// A sentence said in one place, that no caller acts on.
    #[error("{0}")]
    Refused(String),
}

impl From<prw_core::wire::Failure> for Error {
    fn from(failure: prw_core::wire::Failure) -> Self {
        Self::Stored(failure.line)
    }
}

/// Until every caller crate is converted: a caller that still returns `String` keeps its `?` and its words.
impl From<Error> for String {
    fn from(why: Error) -> String {
        why.to_string()
    }
}
