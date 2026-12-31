use crate::process::Failed;
pub use prw_types::tokenplace::TokenPlace;

#[cfg_attr(any(test, feature = "mocks"), mockall::automock)]
pub trait Tokens: Send + Sync {
    fn forget_github(&self, host: &str) -> Result<(), Failed>;
    fn forget_jira(&self) -> Result<(), Failed>;
    fn clean_legacy_slack(&self) -> Result<(), Failed>;
}
