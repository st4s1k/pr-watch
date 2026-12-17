use serde::{Deserialize, Serialize};

use super::dev::Dev;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PullState {
    Draft,
    #[default]
    Open,
    Merged {
        sha: String,
        dev: Dev,
    },
    Closed,
}

impl PullState {
    pub fn over(&self) -> bool {
        matches!(self, PullState::Merged { .. } | PullState::Closed)
    }
}
