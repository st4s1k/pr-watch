use std::path::PathBuf;

use crate::checkouts::UNSAVED;
use prw_core::{FileLockError, GitError};

#[derive(Debug, thiserror::Error)]
pub enum CheckoutsError {
    #[error("{} has changes: its owner is working there", .0.display())]
    OwnerWorking(PathBuf),
    #[error("{}: {}", UNSAVED, .0.display())]
    Unsaved(PathBuf),
    #[error("{0}: there is no checkout to move")]
    NoCheckout(String),
    #[error("{0}: there is nothing left to keep")]
    NothingToKeep(String),
    #[error("{0}: your changes clash with the PR's new head; they are left as they were")]
    Clash(String),
    #[error("cannot remove {at}: {why}")]
    NotRemoved {
        at: String,
        #[source]
        why: std::io::Error,
    },
    #[error("cannot make {}: {why}", folder.display())]
    NotMade {
        folder: PathBuf,
        #[source]
        why: std::io::Error,
    },
    #[error("{} is in the way: it holds files and no git folder", .0.display())]
    InTheWay(PathBuf),
    #[error(transparent)]
    Lock(#[from] FileLockError),
    #[error(transparent)]
    Git(#[from] GitError),
}
