use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Stored(String),
    #[error(transparent)]
    Store(#[from] prw_store::StoreError),
    #[error("{} is the root, or it is or holds the home folder, not prw's state folder: nothing is deleted", .0.display())]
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

impl From<prw_types::failure::Failure> for Error {
    fn from(failure: prw_types::failure::Failure) -> Error {
        Error::Stored(failure.line)
    }
}

#[cfg(test)]
#[path = "tests/error.rs"]
mod tests;
