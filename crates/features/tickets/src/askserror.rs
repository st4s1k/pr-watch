#[derive(Debug, thiserror::Error)]
pub enum AsksError {
    #[error("no ask {0} waits")]
    NoAsk(String),
    #[error("pr-watch.db: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("{0}")]
    NoRandom(#[from] getrandom::Error),
    #[error("{0}")]
    Refused(String),
}
