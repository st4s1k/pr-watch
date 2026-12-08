use serde_json::{json, Value};

const UNKNOWN: &str = "status unknown";

pub struct Blockers<'a> {
    pub list: &'a [Value],
    pub prefix: &'a str,
    pub status_with_more: bool,
}

impl Blockers<'_> {
    fn status(one: &Value) -> &str {
        one["status"]
            .as_str()
            .filter(|name| !name.is_empty())
            .unwrap_or(UNKNOWN)
    }

    fn hover(&self) -> String {
        self.list
            .iter()
            .map(|one| {
                format!(
                    "{} {} · {}",
                    one["word"].as_str().unwrap_or(""),
                    one["key"].as_str().unwrap_or(""),
                    Self::status(one)
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    pub fn of_row(row: &Value, waits_for: Option<&str>) -> Option<Value> {
        let open: Vec<Value> = row["blockedBy"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|one| one["key"].is_string() && one["key"].as_str() != waits_for)
            .cloned()
            .collect();
        Blockers {
            list: &open,
            prefix: "Jira: ",
            status_with_more: false,
        }
        .line()
    }

    pub fn line(&self) -> Option<Value> {
        let first = self.list.first()?;
        let key = first["key"].as_str().unwrap_or("");
        let lead = format!("{}{} ", self.prefix, first["word"].as_str().unwrap_or(""));
        let more = self.list.len() - 1;
        let status = format!(" · {}", Self::status(first));
        let (rest, hover) = match more {
            0 => (status, String::new()),
            _ if self.status_with_more => (format!("{status} and {more} more"), self.hover()),
            _ => (format!(" and {more} more"), self.hover()),
        };
        Some(
            json!({"lead": lead, "key": key, "url": first["url"], "rest": rest,
            "text": format!("{lead}{key}{rest}"), "hover": hover}),
        )
    }
}

#[cfg(test)]
#[path = "tests/blockers.rs"]
mod tests;
