use serde_json::{json, Value};

pub struct Line<'a>(pub &'a Value);

impl Line<'_> {
    fn text(&self, key: &str) -> &str {
        self.0[key].as_str().unwrap_or_default()
    }

    fn release(&self) -> &str {
        match self.text("newVersion") {
            "" => "the release",
            release => release,
        }
    }

    fn auto(&self) -> bool {
        self.0["autoUpdate"] == true
    }

    fn reasons(&self) -> Vec<String> {
        let status = self.0;
        let mut found = Vec::new();
        if status["dirty"]
            .as_array()
            .is_some_and(|list| !list.is_empty())
        {
            found.push("this copy has local changes".to_string());
        }
        if status["ahead"].as_u64().unwrap_or(0) > 0 {
            found.push(format!("this copy and {} have diverged", self.release()));
        }
        if let Some(why) = status["autoWait"]["why"].as_str() {
            found.push(why.to_string());
        }
        let failed = &status["autoResult"];
        if failed["ok"] == false {
            let said = failed["message"].as_str().unwrap_or_default();
            found.push(
                said.strip_prefix("Update not installed: ")
                    .unwrap_or(said)
                    .to_string(),
            );
        }
        found
    }

    fn show(&self, reasons: &[String]) -> &'static str {
        let waiting = self.0["behind"].as_u64().unwrap_or(0) > 0 && self.0["installing"].is_null();
        match (waiting, self.auto(), reasons.is_empty()) {
            (false, _, _) | (true, true, true) => "none",
            (true, true, false) => "line",
            (true, false, _) => "button",
        }
    }

    fn notes(&self) -> Vec<Value> {
        let bullets = |lines: &Value| -> Vec<String> {
            lines
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(|line| {
                    line.trim_start()
                        .trim_start_matches(['-', '*'])
                        .trim()
                        .to_string()
                })
                .collect()
        };
        let changes = self.0["changes"].as_array().cloned().unwrap_or_default();
        let mut notes: Vec<Value> = changes
            .iter()
            .map(|one| {
                let title = match (one["version"].as_str(), one["date"].as_str()) {
                    (Some(version), Some(date)) => format!("{version} \u{b7} {date}"),
                    _ => one["title"].as_str().unwrap_or_default().to_string(),
                };
                let parts: Vec<Value> = one["parts"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|part| json!({"title": part["title"], "lines": bullets(&part["lines"])}))
                    .collect();
                json!({"title": title, "lines": bullets(&one["lines"]), "parts": parts})
            })
            .collect();
        let commits: Vec<String> = self.0["commits"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|one| {
                format!(
                    "{} {}",
                    one["sha"].as_str().unwrap_or_default(),
                    one["title"].as_str().unwrap_or_default()
                )
            })
            .collect();
        if notes.is_empty() && !commits.is_empty() {
            notes.push(json!({"title": "Changes", "lines": commits, "parts": []}));
        }
        notes
    }

    pub fn answer(&self) -> Value {
        let reasons = self.reasons();
        let show = self.show(&reasons);
        let why = reasons.first().filter(|_| show == "line").cloned();
        json!({"show": show, "words": format!("{} available", self.release()), "why": why,
            "dialog": {"sub": format!("{} \u{2192} {} \u{b7} the newest release on {}", self.text("version"), self.release(), self.text("ref")),
                "warnings": reasons, "notes": self.notes()}})
    }
}

#[cfg(test)]
#[path = "tests/line.rs"]
mod tests;
