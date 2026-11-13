//! What the switch from the old app, or the clean-up after it, could not do (the pattern:
//! `crates/features/firstrun/src/error.rs`).
use std::path::PathBuf;

/// Why the switch did not start, or the old files were not cleaned up.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// A kept row's refusal, with the words it had.
    #[error("{0}")]
    Stored(String),
    /// What opening pr-watch.db said, a `String` until the store is converted.
    #[error("{0}")]
    Db(String),
    #[error("{} is the home folder or the root, not prw's state folder: nothing is deleted", .0.display())]
    TooWide(PathBuf),
    #[error("it is not a worktree (no .git file)")]
    NotAWorktree,
    #[error("its .git file names no repository")]
    NoRepository,
    #[error("its repository is not found")]
    RepositoryGone,
    #[error("its clone {} is gone", .0.display())]
    CloneGone(PathBuf),
}

impl From<prw_core::wire::Failure> for Error {
    fn from(failure: prw_core::wire::Failure) -> Error {
        Error::Stored(failure.line)
    }
}
