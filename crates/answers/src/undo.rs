use serde::{Deserialize, Serialize};

use crate::wire::NullDefault;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct UndoRow {
    #[serde(deserialize_with = "NullDefault::read")]
    pub section: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub label: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub what: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub key: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct UndoList {
    #[serde(deserialize_with = "NullDefault::read")]
    pub rows: Vec<UndoRow>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub at: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub by: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub mark: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub broken: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub why: String,
}

impl UndoList {
    pub fn can(&self) -> bool {
        !self.rows.is_empty() || !self.broken.is_empty()
    }
}
