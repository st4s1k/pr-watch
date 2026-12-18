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
    #[error("session {0} runs an older host that takes no size")]
    Older(String),
    #[error("session {0} closed without an answer")]
    NoAnswer(String),
    #[error("session {0} does not take input now")]
    NotTakingInput(String),
}
