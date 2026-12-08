use std::ops::Deref;

use serde::Serialize;
use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(transparent)]
pub struct RichText(Value);

impl From<Value> for RichText {
    fn from(doc: Value) -> Self {
        Self(doc)
    }
}

impl Deref for RichText {
    type Target = Value;

    fn deref(&self) -> &Value {
        &self.0
    }
}
