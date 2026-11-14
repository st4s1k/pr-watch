//! What a ticket's job could not do (DECISIONS "Errors are typed inside a crate and carried with context at the edge").
//! The pattern is `crates/features/firstrun/src/error.rs`; each message is the words people read.
use std::path::PathBuf;

/// What the tickets crate could not do.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("pr-watch.db: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("{0}")]
    Io(#[from] std::io::Error),
    #[error("{0}")]
    Json(#[from] serde_json::Error),
    /// What gh or GitHub answered through the core.
    #[error(transparent)]
    Github(#[from] prw_core::GithubError),
    #[error(transparent)]
    Store(#[from] prw_core::StoreError),
    #[error(transparent)]
    CoreGit(#[from] prw_core::GitError),
    #[error(transparent)]
    Checkouts(#[from] prw_core::CheckoutsError),
    #[error(transparent)]
    Settings(#[from] prw_core::SettingsError),
    #[error(transparent)]
    Client(#[from] prw_core::session::ClientError),
    #[error(transparent)]
    Turn(#[from] prw_core::TurnError),
    #[error("{0}")]
    Sessions(#[from] prw_sessions::Error),
    /// The core's answer when GitHub did not say whether a write landed: the same words and "say the word again".
    #[error("{0}: say the word again")]
    TryAgain(prw_core::GithubError),
    #[error("{0}")]
    NotAKey(#[from] prw_core::prkey::NotAKey),
    #[error("{0}")]
    NoRandom(#[from] getrandom::Error),
    /// What the keep's notes said, as the words of a failure.
    #[error("{0}")]
    Stored(String),
    /// What git said: its last words.
    #[error("{0}")]
    Git(String),
    /// What the ticket's version said: the page shows an old one, serve answers 409.
    #[error("{}", crate::ticket::STALE)]
    Stale,
    #[error("{0} is no Jira key")]
    NoJiraKey(String),
    #[error("{0} is not one of your repos")]
    NotYourRepo(String),
    #[error("No installed skill named {0}")]
    NoSkill(String),
    #[error("{} cannot be written: {why}", path.display())]
    NotWritten {
        path: PathBuf,
        #[source]
        why: std::io::Error,
    },
    #[error("{} cannot be made: {why}", folder.display())]
    NotMade {
        folder: PathBuf,
        #[source]
        why: std::io::Error,
    },
    #[error("{0} is not among your tickets: the check reads Jira")]
    NotAmongYours(String),
    #[error("no session of PR Watch works on {0}")]
    NoSessionWorks(String),
    #[error("{key} has no question {id}")]
    NoQuestion { key: String, id: String },
    #[error("An answer is 1 to {} characters", crate::others::LONGEST)]
    AnswerLength,
    #[error("no ask {0} waits")]
    NoAsk(String),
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

impl From<prw_core::git::Failed> for Error {
    fn from(failed: prw_core::git::Failed) -> Self {
        Self::Git(prw_core::git::said(failed))
    }
}

/// Until every caller crate is converted: a caller that still returns `String` keeps its `?` and its words.
impl From<Error> for String {
    fn from(why: Error) -> String {
        why.to_string()
    }
}
