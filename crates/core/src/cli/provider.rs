use std::path::Path;

use crate::plan::Plan;
use crate::process::Failed;
use crate::turn::Turn;
use crate::{PlanError, TurnError};

pub const MESSAGE_LIMIT: u64 = 120;

#[cfg_attr(any(test, feature = "mocks"), mockall::automock)]
pub trait Provider: Send + Sync {
    fn message(&self, dir: &Path, prompt: &str, name: &str) -> Result<String, Failed>;
    fn turn<'a>(&self, turn: &'a Turn<'a>) -> Result<String, TurnError>;
    fn plan(&self) -> Result<Plan, PlanError>;
}
