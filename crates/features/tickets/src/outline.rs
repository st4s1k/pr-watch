use prw_core::jira::adf;
use serde_json::Value;

pub(crate) struct Outline(Vec<(String, String)>);

impl Outline {
    pub(crate) fn of(nodes: &[Value]) -> Outline {
        let mut found = Vec::new();
        let mut section = String::new();
        let text = |node: &Value| {
            adf::plain(node)
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        };
        for node in nodes {
            let kind = node["type"].as_str().unwrap_or_default();
            let content = node["content"].as_array().into_iter().flatten();
            if kind == "heading" {
                section = text(node);
            } else if kind == "table" {
                for row in content {
                    let cells: Vec<String> = row["content"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .map(text)
                        .collect();
                    found.push((section.clone(), cells.join(" | ")));
                }
            } else if kind == "bulletList" || kind == "orderedList" {
                for item in content {
                    found.push((section.clone(), text(item)));
                }
            } else {
                found.push((section.clone(), text(node)));
            }
        }
        Outline(found)
    }

    pub(crate) fn changes(&self, after: &Outline) -> Vec<String> {
        let mut left = after.0.clone();
        let mut lines = Vec::new();
        for one in &self.0 {
            match left.iter().position(|other| other == one) {
                Some(at) => {
                    left.remove(at);
                }
                None => lines.push(format!("  - [{}] {}", one.0, one.1)),
            }
        }
        lines.extend(left.iter().map(|one| format!("  + [{}] {}", one.0, one.1)));
        lines
    }
}

impl Outline {
    pub(crate) fn held(&self, section: &str) -> Vec<String> {
        self.0
            .iter()
            .filter(|(name, _)| name == section)
            .map(|(name, text)| format!("  = [{name}] {text}"))
            .collect()
    }
}
