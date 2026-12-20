use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::wire::NullDefault;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct UpdateStatus {
    #[serde(deserialize_with = "NullDefault::read")]
    pub version: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub behind: u64,
    pub new_version: Option<String>,
}

impl UpdateStatus {
    pub fn from_json(value: &Value) -> Self {
        Self {
            version: value["version"].as_str().unwrap_or_default().to_string(),
            behind: value["behind"].as_u64().unwrap_or(0),
            new_version: value["newVersion"].as_str().map(str::to_string),
        }
    }

    pub fn available(&self) -> Option<&str> {
        (self.behind > 0)
            .then_some(self.new_version.as_deref())
            .flatten()
    }
}
