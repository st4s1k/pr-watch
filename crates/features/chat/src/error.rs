#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("pr-watch.db: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("{0}")]
    Sessions(#[from] prw_sessions::Error),
    #[error(transparent)]
    Chat(#[from] prw_core::ChatError),
    #[error(transparent)]
    Client(#[from] prw_core::session::ClientError),
    #[error("the chat is gone")]
    Gone,
    #[error("its session did not start")]
    NotStarted,
}

impl From<Error> for String {
    fn from(why: Error) -> String {
        why.to_string()
    }
}
