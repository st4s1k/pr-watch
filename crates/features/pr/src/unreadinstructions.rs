use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
#[error("your instructions list cannot be read: {}: {why}", path.display())]
pub struct UnreadInstructions {
    pub path: PathBuf,
    pub why: String,
}
