#[derive(Debug, thiserror::Error)]
pub enum ProgramsError {
    #[error("no installer here: download it from {0}")]
    NoInstaller(String),
    #[error("the installer did not end in time")]
    InstallerTimedOut,
    #[error("{0}")]
    Said(String),
}
