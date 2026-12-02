use std::path::Path;

use crate::plan::Plan;
use crate::process::Failed;
use crate::PlanError;

#[cfg_attr(any(test, feature = "mocks"), mockall::automock)]
pub trait ClaudeLink: Send + Sync {
    fn message(&self, dir: &Path, prompt: &str, name: &str) -> Result<String, Failed>;
    fn plan(&self) -> Result<Plan, PlanError>;
}
