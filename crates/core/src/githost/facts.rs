use serde::{Deserialize, Deserializer};

use prw_types::commitsha::CommitSha;
use prw_types::gitlogin::GitLogin;

#[derive(Debug, PartialEq, Eq, Deserialize)]
pub struct Facts {
    #[serde(rename = "state", deserialize_with = "Facts::open")]
    pub open: bool,
    pub head: CommitSha,
    pub author: GitLogin,
    pub base: String,
    pub default_branch: String,
}

impl Facts {
    fn open<'de, D: Deserializer<'de>>(state: D) -> Result<bool, D::Error> {
        Ok(match RestState::deserialize(state)? {
            RestState::Open => true,
            RestState::Closed => false,
        })
    }

    pub fn to_default(&self) -> bool {
        self.default_branch.is_empty() || self.base == self.default_branch
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum RestState {
    Open,
    Closed,
}
