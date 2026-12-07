use serde::Serialize;
use serde_json::json;

use prw_types::failure::{refused, Failure};

use super::Message;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Fault {
    pub code: String,
    pub surface_id: String,
    pub path: String,
    pub message: String,
}

impl Fault {
    pub fn invalid(surface_id: &str, path: &str, message: impl Into<String>) -> Self {
        Self {
            code: "VALIDATION_FAILED".into(),
            surface_id: surface_id.into(),
            path: path.into(),
            message: message.into(),
        }
    }

    pub fn integrity(surface_id: &str, message: impl Into<String>) -> Self {
        Self {
            code: "INTEGRITY_ERROR".into(),
            surface_id: surface_id.into(),
            path: String::new(),
            message: message.into(),
        }
    }

    pub fn line(&self) -> String {
        json!({"version": Message::VERSION, "error": self}).to_string()
    }
}

impl From<Fault> for Failure {
    fn from(fault: Fault) -> Failure {
        refused(fault.line())
    }
}
