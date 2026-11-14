//! What installing or removing the ticket board could not do.
use crate::ReleaseError;

/// Why the ticket board's plugin is not installed or removed.
#[derive(Debug, thiserror::Error)]
pub enum BoardError {
    #[error("Claude Code was not found")]
    NoClaude,
    #[error("claude did not answer in time")]
    TimedOut,
    #[error("{0}")]
    Said(String),
    #[error("ticket board: not installed, {0}")]
    NotInstalled(#[source] Box<BoardError>),
    #[error("ticket board: not removed, {0}")]
    NotRemoved(#[source] Box<BoardError>),
    #[error(transparent)]
    Release(#[from] ReleaseError),
}
