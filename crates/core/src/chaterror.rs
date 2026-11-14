//! What keeping a chat or its messages could not do.

/// What keeping a chat or its messages could not do.
#[derive(Debug, thiserror::Error)]
pub enum ChatError {
    /// A new chat id with no random bytes: only what the system said.
    #[error("{0}")]
    ChatId(#[source] getrandom::Error),
    #[error("the chat was not kept")]
    ChatNotKept,
    #[error("pr-watch.db: {0}")]
    Db(#[from] rusqlite::Error),
}
