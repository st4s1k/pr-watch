#[derive(Debug, thiserror::Error)]
pub enum FileLockError {
    #[error("no lock file: {0}")]
    NotOpened(std::io::Error),
    #[error("lock: {0}")]
    NotLocked(std::io::Error),
}
