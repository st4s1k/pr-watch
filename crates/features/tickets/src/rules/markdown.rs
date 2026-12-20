use prw_core::jira::adf;
use serde_json::{json, Value};

pub struct Markdown;

impl Markdown {
    pub fn inline(text: &str) -> Vec<Value> {
        adf::inline_nodes(text)
    }

    pub fn paragraph(text: &str) -> Value {
        let content = Self::inline(text);
        if content.is_empty() {
            json!({"type": "paragraph"})
        } else {
            json!({"type": "paragraph", "content": content})
        }
    }

    pub fn plain(text: &str) -> String {
        adf::plain(&Self::paragraph(text)).trim().to_string()
    }

    pub fn link(label: &str, url: &str) -> String {
        format!("[{label}]({url})")
    }
}
