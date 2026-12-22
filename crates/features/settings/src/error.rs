use std::io;
use std::path::PathBuf;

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
    #[error("no reference repo {key}; known: {known}")]
    NoRefRepo { key: String, known: String },
    #[error("{0}")]
    Git(String),
    #[error(transparent)]
    CoreGit(#[from] prw_core::GitError),
    #[error(transparent)]
    Store(#[from] prw_store::StoreError),
    #[error("{0}")]
    Refused(String),
}

impl Error {
    pub(crate) fn refusal(&self) -> String {
        match self {
            Self::Unreadable(_) | Self::NotObject | Self::NoParse(_) => {
                format!("{self}: Undo last save, or fix it by hand first")
            }
            Self::NoConfig
            | Self::NoConfigAt(_)
            | Self::NoBackup(_)
            | Self::NotSaved { .. }
            | Self::Json { .. }
            | Self::UnknownRepo(_)
            | Self::NoRefRepo { .. }
            | Self::Git(_)
            | Self::CoreGit(_)
            | Self::Store(_)
            | Self::Refused(_) => self.to_string(),
        }
    }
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
