use prw_core::session::ClientError;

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
