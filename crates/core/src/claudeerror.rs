//! What reading or writing Claude Code's settings file could not do.
use std::path::PathBuf;

/// What reading or writing Claude Code's settings file could not do.
#[derive(Debug, thiserror::Error)]
pub enum ClaudeError {
    #[error("{} is not a settings object", .0.display())]
    NotSettings(PathBuf),
    #[error("{} is not valid JSON ({why})", path.display())]
    NotValidJson {
        path: PathBuf,
        #[source]
        why: serde_json::Error,
    },
    #[error("{} is not valid JSON ({why})", path.display())]
    Unreadable {
        path: PathBuf,
        #[source]
        why: std::io::Error,
    },
    #[error("the backup is not kept: {0}")]
    BackupNotKept(#[source] std::io::Error),
    #[error("{} is not written: {why}", path.display())]
    NotWritten {
        path: PathBuf,
        #[source]
        why: std::io::Error,
    },
    #[error("{step}: {why}")]
    Json {
        step: &'static str,
        why: serde_json::Error,
    },
}
