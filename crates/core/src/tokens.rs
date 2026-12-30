use crate::process::Failed;
pub use prw_types::tokenplace::TokenPlace;

#[cfg_attr(any(test, feature = "mocks"), mockall::automock)]
pub trait Tokens: Send + Sync {
    fn forget_github(&self, host: &str) -> Result<(), Failed>;
    fn forget_jira(&self) -> Result<(), Failed>;
    fn forget_slack(&self) -> Result<(), Failed>;
    fn slack_place(&self) -> TokenPlace {
        TokenPlace::None
    }
}
