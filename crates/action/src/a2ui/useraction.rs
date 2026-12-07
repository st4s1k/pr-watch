use serde::Serialize;
use serde_json::{json, Value};

use super::Message;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserAction {
    pub name: String,
    pub surface_id: String,
    pub source_component_id: String,
    pub timestamp: String,
    pub context: Value,
}

impl UserAction {
    pub fn value(&self) -> Value {
        json!({"version": Message::VERSION, "action": self})
    }

    pub fn line(&self) -> String {
        self.value().to_string()
    }
}
