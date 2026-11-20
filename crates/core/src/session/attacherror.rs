//! What attaching your terminal to a session could not do.
use super::ClientError;

/// What attaching your terminal to a session could not do.
#[derive(Debug, thiserror::Error)]
pub enum AttachError {
    #[error("prw attach needs a terminal")]
    NoTerminal,
    #[error("{step}: {why}")]
    Io {
        step: &'static str,
        why: std::io::Error,
    },
    #[error(transparent)]
    Client(#[from] ClientError),
}
