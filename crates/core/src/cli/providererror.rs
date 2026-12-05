#[derive(Debug, thiserror::Error)]
pub enum ProviderError {
    #[error("{0}")]
    Failed(String),
    #[error("the provider timed out")]
    TimedOut,
    #[error("the provider program is not installed")]
    NotInstalled,
}
