use serde_json::Value;

pub fn module_json(text: &str) -> Value {
    let json = text
        .split_once("export default ")
        .expect("a default export")
        .1;
    serde_json::from_str(json.trim().trim_end_matches(';')).expect("JSON")
}
