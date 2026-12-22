use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum OpenError {
    #[error("the system's opener did not start: {0}")]
    OpenerNotStarted(#[source] std::io::Error),
    #[error("the system's opener failed for {}", .0.display())]
    OpenerFailed(PathBuf),
    #[error("the system's opener {} for {}", crate::process::STOPPED, .0.display())]
    TimedOut(PathBuf),
    #[error("PR Watch did not come back, not even as a new instance")]
    NotBack,
    #[error("cannot tell whether PR Watch came back: {0}")]
    LockUnread(String),
    #[error("{step}: {why}")]
    Io {
        step: &'static str,
        why: std::io::Error,
    },
}
