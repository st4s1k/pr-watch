//! What sending one message to one of your sessions could not do.

/// Why the messenger did not send.
#[derive(Debug, thiserror::Error)]
pub enum MessengerError {
    #[error("{0} takes no session messages")]
    NoMessages(String),
    #[error("the send took more than {0} s")]
    TimedOut(u64),
    /// What the messenger said it could not send.
    #[error("{0}")]
    Said(String),
    #[error("the messenger said neither SENT nor FAILED")]
    NoVerdict,
    #[error(transparent)]
    Env(#[from] prw_core::session::EnvError),
}
