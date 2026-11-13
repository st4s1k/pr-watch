//! What a log read, a session log export or the support bundle could not do (the pattern:
//! `crates/features/firstrun/src/error.rs`).
use std::io;
use std::path::PathBuf;

/// Why a log was not read, a session log not exported or the support bundle not made.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{}: {why}", path.display())]
    File { path: PathBuf, why: io::Error },
    #[error("the support bundle was not made: {0}")]
    NotBundled(#[source] io::Error),
    #[error("the support bundle was not made: {0}")]
    NotZipped(#[from] zip::result::ZipError),
    #[error("{0}")]
    Errors(#[from] prw_errors::Error),
}
