use serde_json::Value;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ModelFlags {
    pub model: String,
    pub effort: String,
    pub orchestrator: Option<Value>,
}
