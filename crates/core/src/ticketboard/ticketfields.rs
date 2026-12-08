use std::ops::Deref;

use serde::Serialize;
use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(transparent)]
pub struct TicketFields(Value);

impl From<Value> for TicketFields {
    fn from(fields: Value) -> Self {
        Self(fields)
    }
}

impl Deref for TicketFields {
    type Target = Value;

    fn deref(&self) -> &Value {
        &self.0
    }
}
