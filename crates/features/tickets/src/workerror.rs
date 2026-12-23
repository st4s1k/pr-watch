use std::path::PathBuf;

use prw_core::git::OwnWork;

use crate::InstructionsError;

#[derive(Debug, thiserror::Error)]
pub enum WorkError {
    #[error("{} cannot be made: {why}", folder.display())]
    NotMade {
        folder: PathBuf,
        #[source]
        why: std::io::Error,
    },
    #[error("its age cannot be read: {0}")]
    NotDated(#[source] std::io::Error),
    #[error("{} was being removed and is not whole, but {own}: save what you need from it, then delete that folder", place.display())]
    HalfRemoved { place: PathBuf, own: OwnWork },
    #[error("{0}")]
    Git(String),
    #[error(transparent)]
    CoreGit(#[from] prw_core::GitError),
    #[error(transparent)]
    Github(#[from] prw_core::HostError),
    #[error(transparent)]
    Checkouts(#[from] prw_store::CheckoutsError),
    #[error("{0}")]
    DbFailure(String),
    #[error("{0}")]
    Stored(String),
    #[error("{0}")]
    Sessions(#[from] prw_sessions::Error),
    #[error(transparent)]
    Instructions(#[from] InstructionsError),
}

impl From<prw_types::failure::Failure> for WorkError {
    fn from(failure: prw_types::failure::Failure) -> Self {
        if failure.store {
            Self::DbFailure(failure.line)
        } else {
            Self::Stored(failure.line)
        }
    }
}

impl From<prw_core::git::Failed> for WorkError {
    fn from(failed: prw_core::git::Failed) -> Self {
        Self::Git(prw_core::git::said(failed))
    }
}
