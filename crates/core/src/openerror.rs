//! What opening or revealing a file or folder could not do.
use std::path::PathBuf;

/// What opening or revealing a file or folder could not do.
#[derive(Debug, thiserror::Error)]
pub enum OpenError {
    #[error("the system's opener did not start: {0}")]
    OpenerNotStarted(#[source] std::io::Error),
    #[error("the system's opener failed for {}", .0.display())]
    OpenerFailed(PathBuf),
    #[error("{step}: {why}")]
    Io {
        step: &'static str,
        why: std::io::Error,
    },
}
