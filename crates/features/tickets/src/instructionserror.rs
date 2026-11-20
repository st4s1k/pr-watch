//! What changing your instructions or writing the skill of Start in my session could not do.
use std::path::PathBuf;

/// Why an instruction was not changed, or the skill of Start in my session was not written.
#[derive(Debug, thiserror::Error)]
pub enum InstructionsError {
    #[error("{0} is not one of your repos")]
    NotYourRepo(String),
    #[error("No installed skill named {0}")]
    NoSkill(String),
    #[error("{} cannot be written: {why}", path.display())]
    NotWritten {
        path: PathBuf,
        #[source]
        why: std::io::Error,
    },
    #[error("{step}: {why}")]
    Io {
        step: &'static str,
        why: std::io::Error,
    },
    #[error("{step}: {why}")]
    Json {
        step: &'static str,
        why: serde_json::Error,
    },
    /// A sentence said in one place, that no caller acts on.
    #[error("{0}")]
    Refused(String),
}
