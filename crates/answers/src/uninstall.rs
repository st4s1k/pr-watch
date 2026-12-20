use serde::{Deserialize, Serialize};

use crate::wire::NullDefault;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct UninstallAsk {
    pub keep: bool,
    pub in_app: bool,
    pub preview: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Removed {
    #[serde(deserialize_with = "NullDefault::read")]
    pub lines: Vec<String>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub left: Vec<String>,
}

impl Removed {
    pub fn unfinished(&self) -> bool {
        !self.left.is_empty()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum UninstallOutcome {
    Preview {
        ok: bool,
        holds: Vec<String>,
        errors: Vec<String>,
    },
    Done {
        ok: bool,
        lines: Vec<String>,
        left: Vec<String>,
        #[serde(rename = "nothingLeft")]
        nothing_left: bool,
    },
}
