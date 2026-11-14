//! What reading the Claude usage plan could not do.

/// What reading the Claude usage plan could not do.
#[derive(Debug, thiserror::Error)]
pub enum PlanError {
    #[error("no network")]
    NoNetwork,
    #[error("HTTP {0}")]
    Http(u16),
    #[error("the answer changed")]
    AnswerChanged,
    #[error("not logged in to Claude Code")]
    NotLoggedIn,
}
