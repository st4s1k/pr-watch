use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::process::Failed;
use crate::programs::Fix;
use crate::ProgramsError;

#[cfg_attr(any(test, feature = "mocks"), mockall::automock)]
pub trait Programs: Send + Sync {
    fn find(&self, name: &str) -> Option<PathBuf>;
    fn version(&self, program: &Path) -> String;
    fn fix(&self, tool: &str) -> Fix;
    fn install(&self, tool: &str) -> Result<String, ProgramsError>;
    fn run_check(
        &self,
        dir: &Path,
        command: &str,
        limit: Duration,
    ) -> Result<(bool, String), Failed>;
}
