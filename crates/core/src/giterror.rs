//! What finding or running git could not do.

/// What finding or running git could not do.
#[derive(Debug, thiserror::Error)]
pub enum GitError {
    /// What git said, with the repo's name in front where a checkout asked.
    #[error("{0}")]
    Git(String),
    #[error("git cannot run: {0}")]
    GitNotRun(#[source] std::io::Error),
    #[error("git is not installed: PR Watch pushes through it")]
    NoGit,
}
