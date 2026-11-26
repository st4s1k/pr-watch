#[derive(Debug, thiserror::Error)]
pub enum GitError {
    #[error("{0}")]
    Git(String),
    #[error("git cannot run: {0}")]
    GitNotRun(#[source] std::io::Error),
    #[error("git is not installed: PR Watch pushes through it")]
    NoGit,
}
