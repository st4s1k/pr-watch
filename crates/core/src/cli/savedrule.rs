use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::providerrule::ProviderRule;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum SavedRule {
    Readable(ProviderRule),
    Unreadable(Value),
}

impl SavedRule {
    pub fn list(value: &Value) -> Vec<SavedRule> {
        serde_json::from_value(value.clone()).unwrap_or_default()
    }

    pub fn unreadable(value: &Value) -> usize {
        Self::list(value)
            .iter()
            .filter(|rule| matches!(rule, SavedRule::Unreadable(_)))
            .count()
    }
}
