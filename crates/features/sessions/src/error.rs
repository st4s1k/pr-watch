use std::path::PathBuf;

use prw_core::session::EnvError;
use prw_types::SessionId;
use prw_usage::held::Held;

use crate::InstructionsError;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeldError {
    pub message: String,
    pub gate: Option<Held>,
}

impl HeldError {
    pub fn plan(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            gate: None,
        }
    }

    pub fn gate(held: Held, now: i64) -> Self {
        Self {
            message: held.refusal(now),
            gate: Some(held),
        }
    }
}

impl std::fmt::Display for HeldError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl From<String> for HeldError {
    fn from(message: String) -> Self {
        Self::plan(message)
    }
}

impl From<&str> for HeldError {
    fn from(message: &str) -> Self {
        Self::plan(message)
    }
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("pr-watch.db: {0}")]
    Db(#[from] prw_store::store::SqlError),
    #[error("{step}: {why}")]
    Io {
        step: &'static str,
        why: std::io::Error,
    },
    #[error("{} cannot be made: {why}", folder.display())]
    NotMade {
        folder: PathBuf,
        #[source]
        why: std::io::Error,
    },
    #[error("{0}")]
    DbFailure(String),
    #[error("{0}")]
    Stored(String),
    #[error("{0} {1}; nothing was sent")]
    NotNow(String, crate::wait::Wait),
    #[error(transparent)]
    Start(#[from] prw_core::session::StartError),
    #[error(transparent)]
    Client(#[from] prw_core::session::ClientError),
    #[error(transparent)]
    Env(#[from] EnvError),
    #[error(transparent)]
    Store(#[from] prw_store::StoreError),
    #[error(transparent)]
    Checkouts(#[from] prw_store::CheckoutsError),
    #[error("{0} is not an event: stop, approval, idle, end, tool, status, prompt, start, ask")]
    NotAnEvent(String),
    #[error("{}", crate::now::SAY)]
    SayFirst,
    #[error("Your user reads only the chat, not your window. Answer with `ticket-workflow chat {0} say \"<text>\"` before you stop.")]
    SayInChat(String),
    #[error("no session {0} is kept")]
    NoSession(String),
    #[error("{0} is not kept")]
    NotKept(String),
    #[error("{0}")]
    Unread(String),
    #[error("{0} is not a live session")]
    NotLive(String),
    #[error("mine is no kind of session")]
    MineIsNoKind,
    #[error("session {0} is still running")]
    StillRunning(String),
    #[error("session {0} runs already")]
    RunsAlready(String),
    #[error("{by} works in {}: {resumed} is not resumed there", folder.display())]
    CheckoutTaken {
        by: SessionId,
        folder: PathBuf,
        resumed: SessionId,
    },
    #[error("your session on it runs already")]
    MineRuns,
    #[error("unknown skill {0}: the plugin folder has no such skill, no session started")]
    SkillMissing(String),
    #[error("{0}")]
    Held(HeldError),
    #[error(transparent)]
    Instructions(#[from] InstructionsError),
}

impl Error {
    pub fn permission_denied(&self) -> bool {
        matches!(
            self,
            Self::Client(prw_core::session::ClientError::Session { why, .. })
                if why.kind() == std::io::ErrorKind::PermissionDenied
        )
    }

    pub fn gate_hold(&self) -> Option<&Held> {
        if let Self::Held(held) = self {
            held.gate.as_ref()
        } else {
            None
        }
    }

    pub fn whole_mac(&self) -> bool {
        matches!(
            self,
            Self::Db(_)
                | Self::DbFailure(_)
                | Self::Store(_)
                | Self::Env(EnvError::NoClaude | EnvError::NoAgy)
                | Self::Instructions(InstructionsError::UnreadAtStart(_))
        )
    }

    pub fn is_store(&self) -> bool {
        match self {
            Self::DbFailure(_) => true,
            Self::Db(sql) => !matches!(
                sql,
                prw_store::store::SqlError::FromSqlConversionFailure(..)
                    | prw_store::store::SqlError::InvalidColumnType(..)
                    | prw_store::store::SqlError::IntegralValueOutOfRange(..)
            ),
            Self::Io { .. }
            | Self::NotMade { .. }
            | Self::Stored(_)
            | Self::NotNow(..)
            | Self::Start(_)
            | Self::Client(_)
            | Self::Env(_)
            | Self::Store(_)
            | Self::Checkouts(_)
            | Self::NotAnEvent(_)
            | Self::SayFirst
            | Self::SayInChat(_)
            | Self::NoSession(_)
            | Self::NotKept(_)
            | Self::Unread(_)
            | Self::NotLive(_)
            | Self::MineIsNoKind
            | Self::StillRunning(_)
            | Self::RunsAlready(_)
            | Self::CheckoutTaken { .. }
            | Self::MineRuns
            | Self::SkillMissing(_)
            | Self::Held(_)
            | Self::Instructions(_) => false,
        }
    }
}

impl From<Error> for prw_types::failure::Failure {
    fn from(why: Error) -> Self {
        let store = why.is_store();
        let failure = prw_types::failure::usage(why);
        if store {
            failure.as_store()
        } else {
            failure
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

impl From<Error> for String {
    fn from(why: Error) -> String {
        why.to_string()
    }
}

#[cfg(test)]
#[path = "tests/error.rs"]
mod tests;
