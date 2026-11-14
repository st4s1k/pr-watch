//! What preparing or removing a checkout could not do.
use std::path::PathBuf;

use crate::checkouts::UNSAVED;
use crate::GitError;

/// What preparing or removing a checkout could not do.
#[derive(Debug, thiserror::Error)]
pub enum CheckoutsError {
    #[error("{} has changes: its owner is working there", .0.display())]
    OwnerWorking(PathBuf),
    #[error("{}: {}", UNSAVED, .0.display())]
    Unsaved(PathBuf),
    #[error("{0}: there is no checkout to move")]
    NoCheckout(String),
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
    #[error(transparent)]
    Git(#[from] GitError),
}
