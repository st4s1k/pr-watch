use prw_core::started::Started;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RefusedAt {
    version: Option<String>,
    updated: String,
}

impl RefusedAt {
    pub fn now(updated: &str) -> Self {
        Self {
            version: Started::version().map(str::to_string),
            updated: updated.to_string(),
        }
    }
}
