//! What reading the error records could not do (the pattern: `crates/features/firstrun/src/error.rs`).

/// Why the error records or their history could not be read.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("pr-watch.db: {0}")]
    Db(#[from] rusqlite::Error),
}
