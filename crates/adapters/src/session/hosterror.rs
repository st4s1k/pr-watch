#[derive(Debug, thiserror::Error)]
pub enum HostError {
    #[error("no terminal: {0}")]
    NoPty(String),
    #[error("cannot run {command}: {why}")]
    CannotRun { command: String, why: String },
    #[error("resource temporarily unavailable: {0}")]
    ResourceBusy(String),
    #[error("no reader: {0}")]
    NoReader(String),
    #[error("no writer: {0}")]
    NoWriter(String),
    #[error("{step}: {why}")]
    Io {
        step: &'static str,
        why: std::io::Error,
    },
}
