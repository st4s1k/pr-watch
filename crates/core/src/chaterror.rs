#[derive(Debug, thiserror::Error)]
pub enum ChatError {
    #[error("{0}")]
    ChatId(#[source] getrandom::Error),
    #[error("the chat was not kept")]
    ChatNotKept,
    #[error("pr-watch.db: {0}")]
    Db(#[from] rusqlite::Error),
}
