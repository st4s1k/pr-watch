use serde::{Deserialize, Serialize};

use crate::wire::NullDefault;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct UninstallAsk {
    pub keep: bool,
    pub in_app: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AppFate {
    #[default]
    Goes,
    Stays,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Removed {
    #[serde(deserialize_with = "NullDefault::read")]
    pub lines: Vec<String>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub left: Vec<String>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub app: AppFate,
}

impl Removed {
    pub fn unfinished(&self) -> bool {
        !self.left.is_empty()
    }
}

#[cfg(test)]
#[path = "tests/uninstall.rs"]
mod tests;
