//! What a session's host process could not do.

/// What a session's host process could not do.
#[derive(Debug, thiserror::Error)]
pub enum HostError {
    #[error("no terminal: {0}")]
    NoPty(String),
    #[error("cannot run {command}: {why}")]
    CannotRun { command: String, why: String },
    #[error("no reader: {0}")]
    NoReader(String),
    #[error("no writer: {0}")]
    NoWriter(String),
    #[error("{0}")]
    Io(#[from] std::io::Error),
}
