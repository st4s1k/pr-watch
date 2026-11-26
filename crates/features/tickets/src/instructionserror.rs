use std::path::PathBuf;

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
    #[error("{0}")]
    Refused(String),
}
