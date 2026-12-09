#[derive(Debug, thiserror::Error)]
pub enum AsksError {
    #[error("no ask {0} waits")]
    NoAsk(String),
    #[error("pr-watch.db: {0}")]
    Db(#[from] prw_store::store::SqlError),
    #[error("{0}")]
    NoRandom(#[from] getrandom::Error),
    #[error("{0}")]
    Refused(String),
}
