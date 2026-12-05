use serde_json::Value;

#[derive(Clone, Debug, PartialEq)]
pub struct LogCall {
    pub id: String,
    pub name: String,
    pub input: Value,
    pub background: bool,
}
