use std::path::Path;

use crate::process::Failed;

#[cfg_attr(any(test, feature = "mocks"), mockall::automock)]
pub trait ClaudeLink: Send + Sync {
    fn message(&self, dir: &Path, prompt: &str, name: &str) -> Result<String, Failed>;
}
