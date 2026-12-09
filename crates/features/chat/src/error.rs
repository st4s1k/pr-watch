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

impl From<Error> for String {
    fn from(why: Error) -> String {
        why.to_string()
    }
}

#[cfg(test)]
#[path = "tests/error.rs"]
mod tests;
