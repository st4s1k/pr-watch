use prw_types::PrNumber;
use serde::{Deserialize, Serialize};

use super::dev::Dev;
use super::pullstate::PullState;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Pull {
    pub repo: String,
    pub slug: String,
    pub number: PrNumber,
    pub url: String,
    pub ticket: String,
    pub title: String,
    pub state: PullState,
    pub mine: bool,
}

impl Pull {
    pub fn name(&self) -> String {
        format!("{}#{}", self.repo, self.number)
    }

    pub fn open(&self) -> bool {
        self.state == PullState::Open
    }

    pub fn over(&self) -> bool {
        self.state.over()
    }

    pub fn dev(&self) -> Dev {
        match self.state {
            PullState::Merged { dev, .. } => dev,
            PullState::Draft | PullState::Open | PullState::Closed => Dev::Unknown,
        }
    }

    pub fn is(&self, name: &str, number: u64) -> bool {
        self.number.get() == number
            && (self.repo.eq_ignore_ascii_case(name)
                || self
                    .slug
                    .rsplit('/')
                    .next()
                    .is_some_and(|short| short.eq_ignore_ascii_case(name)))
    }
}
