//! What a one-off Claude turn could not do.

/// What a one-off Claude turn could not do.
#[derive(Debug, thiserror::Error)]
pub enum TurnError {
    #[error("Claude Code was not found")]
    NoClaudeCode,
    #[error("{0} went past its time limit")]
    TurnTimedOut(String),
    /// The words a process printed when it failed.
    #[error("{0}")]
    Said(String),
}
