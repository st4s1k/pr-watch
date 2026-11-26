#[derive(Debug, thiserror::Error)]
pub enum TurnError {
    #[error("Claude Code was not found")]
    NoClaudeCode,
    #[error("{0} went past its time limit")]
    TurnTimedOut(String),
    #[error("{0}")]
    Said(String),
}
