use std::time::Duration;

#[derive(Debug, thiserror::Error)]
pub enum StartError {
    #[error("ticket-workflow host needs a command after --")]
    NoCommand,
    #[error("session {0} is running")]
    AlreadyRunning(String),
    #[error("the session socket path is too long: {path} is {len} bytes, the limit is {max}")]
    SocketPathTooLong {
        path: String,
        len: usize,
        max: usize,
    },
    #[error("the host does not start: {0}")]
    HostNotStarted(#[source] std::io::Error),
    #[error("the session's program ended at once: {0}")]
    EndedAtOnce(String),
    #[error("the host ended at once ({0}) and kept no word on why")]
    HostEndedAtOnce(String),
    #[error("the host did not answer within {0:?}")]
    HostSilent(Duration),
    #[error("{0} is not next to prw")]
    HostMissing(String),
    #[error("{step}: {why}")]
    Io {
        step: &'static str,
        why: std::io::Error,
    },
}
