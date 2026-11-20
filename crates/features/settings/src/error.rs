//! What a settings job could not do (DECISIONS "Errors are typed inside a crate and carried with context at the edge").
//! The pattern is `crates/features/firstrun/src/error.rs`; each message is the words people read.
use std::io;
use std::path::PathBuf;

/// What the settings crate could not do.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("config.json cannot be read: {0}")]
    Unreadable(#[source] io::Error),
    #[error("config.json is not a JSON object")]
    NotObject,
    #[error("config.json does not parse: line {}: {}", .0.line(), .0)]
    NoParse(#[source] serde_json::Error),
    #[error("no config.json yet: run the setup first")]
    NoConfig,
    #[error("no config at {}", .0.display())]
    NoConfigAt(PathBuf),
    #[error("the backup is not kept: {0}")]
    NoBackup(#[source] io::Error),
    #[error("{} is not saved: {why}", path.display())]
    NotSaved {
        path: PathBuf,
        #[source]
        why: io::Error,
    },
    #[error("{step}: {why}")]
    Json {
        step: &'static str,
        why: serde_json::Error,
    },
    #[error("unknown repo {0}")]
    UnknownRepo(String),
    /// A reference repo no key or path names; `known` is the list, or the hint when there is none.
    #[error("no reference repo {key}; known: {known}")]
    NoRefRepo { key: String, known: String },
    /// What git said on a call: its last words.
    #[error("{0}")]
    Git(String),
    #[error(transparent)]
    CoreGit(#[from] prw_core::GitError),
    #[error(transparent)]
    Store(#[from] prw_core::StoreError),
    /// A sentence said in one place, that no caller acts on.
    #[error("{0}")]
    Refused(String),
}

impl From<prw_core::git::Failed> for Error {
    fn from(failed: prw_core::git::Failed) -> Self {
        Self::Git(prw_core::git::said(failed))
    }
}

impl From<Error> for String {
    fn from(error: Error) -> Self {
        error.to_string()
    }
}

impl From<&str> for Error {
    fn from(words: &str) -> Self {
        Self::Refused(words.into())
    }
}

#[cfg(test)]
#[path = "tests/error.rs"]
mod tests;
