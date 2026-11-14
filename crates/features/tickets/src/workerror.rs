//! What choosing where a ticket works and making its checkout could not do.
use std::path::PathBuf;

use crate::InstructionsError;

/// Why a ticket's folder was not made, kept, or its plan session not started in it.
#[derive(Debug, thiserror::Error)]
pub enum WorkError {
    #[error("{} cannot be made: {why}", folder.display())]
    NotMade {
        folder: PathBuf,
        #[source]
        why: std::io::Error,
    },
    /// What git said: its last words.
    #[error("{0}")]
    Git(String),
    #[error(transparent)]
    CoreGit(#[from] prw_core::GitError),
    #[error(transparent)]
    Checkouts(#[from] prw_core::CheckoutsError),
    /// What the keep's notes said, as the words of a failure.
    #[error("{0}")]
    Stored(String),
    #[error("{0}")]
    Sessions(#[from] prw_sessions::Error),
    #[error(transparent)]
    Instructions(#[from] InstructionsError),
}

impl From<prw_core::wire::Failure> for WorkError {
    fn from(failure: prw_core::wire::Failure) -> Self {
        Self::Stored(failure.line)
    }
}

impl From<prw_core::git::Failed> for WorkError {
    fn from(failed: prw_core::git::Failed) -> Self {
        Self::Git(prw_core::git::said(failed))
    }
}
