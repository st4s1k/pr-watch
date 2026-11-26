use crate::Error;
use serde_json::Value;

pub struct CheckLine<'a> {
    pub steps: &'a Value,
    pub said: &'a str,
}

impl CheckLine<'_> {
    pub fn result(&self) -> Result<String, Error> {
        let read = &self.steps["steps"][0];
        if read["state"] == "done" {
            let summary = read["summary"]
                .as_str()
                .unwrap_or("")
                .replace("PRs", "open PRs");
            return Ok(format!("First check OK: {summary}"));
        }
        let lines: Vec<&str> = read["lines"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|line| line["text"].as_str())
            .collect();
        Err(Error::FirstCheck(if lines.is_empty() {
            self.said.to_string()
        } else {
            lines.join("; ")
        }))
    }
}
