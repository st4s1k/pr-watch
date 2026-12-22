use serde_json::Value;

use crate::draft::Draft;
use crate::Error;

pub struct UpdateSends<'a> {
    pub summary: &'a str,
    pub body: &'a str,
    pub sprint: &'a str,
}

impl<'a> UpdateSends<'a> {
    const FIELDS: [&'static str; 2] = ["summary", "sprint"];
    pub const WORDS: &'static str = "summary, description and sprint";

    pub fn of(draft: &'a Value) -> Self {
        let field = |name: &str| draft["fields"][name].as_str().unwrap_or("");
        Self {
            summary: field("summary"),
            body: draft["body"].as_str().unwrap_or(""),
            sprint: field("sprint").trim(),
        }
    }

    pub fn has(name: &str) -> bool {
        Self::FIELDS.contains(&name)
    }

    pub fn line(draft: &'a Value) -> String {
        if Self::of(draft).sprint.is_empty() {
            "Its summary and description change; nothing else does.".into()
        } else {
            format!(
                "Its {} ({}) change; nothing else does.",
                Self::WORDS,
                Draft::shown(draft, "sprint")
            )
        }
    }

    pub fn takes(draft: &Value, pairs: &[(String, String)]) -> Result<(), Error> {
        if !Draft::is_edit(draft) {
            return Ok(());
        }
        let mut names: Vec<String> = Vec::new();
        for (name, _) in pairs {
            if !Self::has(name) && !names.contains(name) {
                names.push(name.clone());
            }
        }
        if names.is_empty() {
            return Ok(());
        }
        Err(Error::NotOnUpdate {
            key: draft["key"].as_str().unwrap_or("").to_string(),
            names,
        })
    }

    pub fn elsewhere(names: &[String]) -> String {
        let runs: Vec<String> = [("assignee", "assign"), ("parent", "parent")]
            .iter()
            .filter(|(name, _)| names.iter().any(|given| given == name))
            .map(|(name, word)| format!("the {name} run `ticket-workflow jira {word}`"))
            .collect();
        if runs.is_empty() {
            return "Any other field is changed in Jira.".into();
        }
        format!(
            "For {}; any other field is changed in Jira.",
            runs.join(", for ")
        )
    }

    pub fn left_out(dropped: &[String]) -> Option<String> {
        (!dropped.is_empty()).then(|| format!("not sent on an update: {}", dropped.join(", ")))
    }
}
