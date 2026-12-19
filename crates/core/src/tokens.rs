use crate::process::Failed;

#[cfg_attr(any(test, feature = "mocks"), mockall::automock)]
pub trait Tokens: Send + Sync {
    fn forget_github(&self, host: &str) -> Result<(), Failed>;
    fn forget_jira(&self) -> Result<(), Failed>;
}
