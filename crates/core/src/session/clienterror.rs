//! What talking to a session's host could not do.

/// What talking to a session's host could not do.
#[derive(Debug, thiserror::Error)]
pub enum ClientError {
    #[error("no session {0} is running")]
    NotRunning(String),
    #[error("session {id}: {why}")]
    Session {
        id: String,
        #[source]
        why: std::io::Error,
    },
    #[error("session {id}: {why}")]
    BadAnswer {
        id: String,
        #[source]
        why: serde_json::Error,
    },
    #[error("session {0} does not answer as a host")]
    NotAHost(String),
    #[error("session {0} closed without an answer")]
    NoAnswer(String),
}
