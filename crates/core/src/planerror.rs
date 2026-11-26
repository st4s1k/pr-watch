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
