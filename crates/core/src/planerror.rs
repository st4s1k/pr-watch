#[derive(Debug, thiserror::Error)]
pub enum PlanError {
    #[error("no network")]
    NoNetwork,
    #[error("HTTP {0}")]
    Http(u16),
    #[error("HTTP 429")]
    Limited { until: Option<i64> },
    #[error("the answer changed")]
    AnswerChanged,
    #[error("not logged in to Claude Code")]
    NotLoggedIn,
    #[error("{0}")]
    SubscriptionEnded(String),
}
