//! What `prw serve` could not do (the pattern: `crates/features/firstrun/src/error.rs`).
use prw_core::wire::Failure;

/// Why `prw serve` did not start.
#[derive(Debug, thiserror::Error)]
#[allow(clippy::enum_variant_names)]
pub enum Start {
    #[error("prw's own place is not known: {0}")]
    NoOwnPlace(std::io::Error),
    #[error("the page's files are not found: pass --page-dir or set PRW_PAGE_DIR")]
    NoPages,
    #[error("no runtime: {0}")]
    NoRuntime(std::io::Error),
}

/// What a read of the kept records could not do.
#[derive(Debug, thiserror::Error)]
pub enum Read {
    #[error(transparent)]
    Store(#[from] prw_core::StoreError),
    #[error("{0}")]
    Sessions(#[from] prw_sessions::Error),
    #[error("{0}")]
    Fix(#[from] prw_fix::Error),
    #[error("{0}")]
    Activity(#[from] prw_activity::Error),
    #[error("{0}")]
    Errors(#[from] prw_errors::Error),
    #[error("{0}")]
    Task(#[from] tokio::task::JoinError),
    #[error("{}", .0.line)]
    Answered(Failure),
}

impl From<Failure> for Read {
    fn from(failure: Failure) -> Self {
        Self::Answered(failure)
    }
}

/// What the Uninstall press could not do.
#[derive(Debug, thiserror::Error)]
pub enum Uninstall {
    #[error("{0}")]
    Task(#[from] tokio::task::JoinError),
    #[error("{0}")]
    Install(#[from] prw_install::Error),
}

/// Why the next `prw serve` after an update did not start.
#[derive(Debug, thiserror::Error)]
pub enum Restart {
    #[error("{0}")]
    NoOwnPlace(std::io::Error),
    #[error("{0}")]
    NotStarted(std::io::Error),
}
