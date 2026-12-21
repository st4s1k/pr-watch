use serde_json::{Map, Value};

pub const UNCHECKED: &str = "not checked, GitHub does not answer";
pub const SILENT: &str = "GitHub does not answer";

#[derive(Default)]
pub struct Asked {
    pub errors: Map<String, Value>,
    pub notes: Map<String, Value>,
}
