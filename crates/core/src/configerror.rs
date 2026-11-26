use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("which setting?")]
    NoSetting,
    #[error("{} is not saved: {why}", path.display())]
    NotSaved {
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
