use std::path::Path;

use crate::plan::Plan;
use crate::process::Failed;
use crate::turn::Turn;
use crate::{PlanError, TurnError};

#[cfg_attr(any(test, feature = "mocks"), mockall::automock)]
pub trait ClaudeLink: Send + Sync {
    fn message(&self, dir: &Path, prompt: &str, name: &str) -> Result<String, Failed>;
    fn plan(&self) -> Result<Plan, PlanError>;
    fn turn<'a>(&self, turn: &'a Turn<'a>) -> Result<String, TurnError>;
}
