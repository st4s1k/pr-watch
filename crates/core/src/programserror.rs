//! What installing a missing tool could not do.

/// What installing a missing tool could not do.
#[derive(Debug, thiserror::Error)]
pub enum ProgramsError {
    #[error("no installer here: download it from {0}")]
    NoInstaller(String),
    #[error("the installer did not end in time")]
    InstallerTimedOut,
    /// The words a process printed when it failed.
    #[error("{0}")]
    Said(String),
}
