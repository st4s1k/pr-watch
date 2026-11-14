//! What a session's ask for a ticket could not do.

/// Why an ask was not made, kept or taken back.
#[derive(Debug, thiserror::Error)]
pub enum AsksError {
    #[error("no ask {0} waits")]
    NoAsk(String),
    #[error("pr-watch.db: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("{0}")]
    NoRandom(#[from] getrandom::Error),
    /// A sentence said in one place, that no caller acts on.
    #[error("{0}")]
    Refused(String),
}
