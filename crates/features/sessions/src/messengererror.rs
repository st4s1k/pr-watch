#[derive(Debug, thiserror::Error)]
pub enum MessengerError {
    #[error("{0} takes no session messages")]
    NoMessages(String),
    #[error("the send took more than {0} s")]
    TimedOut(u64),
    #[error("{0}")]
    Said(String),
    #[error("the messenger said neither SENT nor FAILED")]
    NoVerdict,
    #[error(transparent)]
    Env(#[from] prw_core::session::EnvError),
}
