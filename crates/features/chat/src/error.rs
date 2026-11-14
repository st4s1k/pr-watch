//! What a chat could not do (DECISIONS "Errors are typed inside a crate and carried with context at the edge"); the
//! pattern is `crates/features/firstrun/src/error.rs`, each message the words people read.

/// What the chat crate could not do.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("pr-watch.db: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("{0}")]
    Sessions(#[from] prw_sessions::Error),
    /// What the core said: the chat's rows and the session host.
    #[error(transparent)]
    Chat(#[from] prw_core::ChatError),
    #[error(transparent)]
    Client(#[from] prw_core::session::ClientError),
    #[error("the chat is gone")]
    Gone,
    #[error("its session did not start")]
    NotStarted,
    #[error("no session")]
    NoSession,
}

/// Until every caller crate is converted: a caller that still returns `String` keeps its `?` and its words.
impl From<Error> for String {
    fn from(why: Error) -> String {
        why.to_string()
    }
}
