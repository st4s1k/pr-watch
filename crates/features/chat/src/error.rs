use prw_core::log;
use prw_sessions::unreadrow::UnreadRow;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("pr-watch.db: {0}")]
    Db(#[from] prw_store::store::SqlError),
    #[error("{0}")]
    Sessions(#[from] prw_sessions::Error),
    #[error(transparent)]
    Chat(#[from] prw_store::ChatError),
    #[error(transparent)]
    Client(#[from] prw_core::session::ClientError),
    #[error("its session was not read: {0}")]
    Unread(#[source] prw_sessions::Error),
    #[error("{0}. Stop this chat, and your next message starts a new session")]
    Damaged(Box<UnreadRow>),
    #[error("nothing was stopped: {0}")]
    NotStopped(#[source] Box<Error>),
    #[error("the chat is gone")]
    Gone,
    #[error("its session did not start")]
    NotStarted,
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Referencing(#[from] jsonschema::ReferencingError),
    #[error(transparent)]
    Schema(#[from] Box<jsonschema::ValidationError<'static>>),
}

impl Error {
    pub(crate) fn is_unread(&self) -> bool {
        matches!(self, Self::Unread(_) | Self::Damaged(_))
    }

    pub(crate) fn log_for(&self, chat: &str) {
        match self {
            Self::Damaged(row) => row.log_once(),
            why => log::action(&format!("chat {chat}: {why}")),
        }
    }
}

impl From<Error> for String {
    fn from(why: Error) -> String {
        why.to_string()
    }
}

#[cfg(test)]
#[path = "tests/error.rs"]
mod tests;
