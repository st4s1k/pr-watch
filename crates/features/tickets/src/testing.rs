use prw_core::clock;
use prw_core::config::Settings;
use prw_core::jirarest::JiraRest;
use prw_core::keep;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use serde_json::{json, Value};

const KEPT: &str = "tickets-statuses";
const DAY: i64 = 86_400;

pub struct Testing(Vec<String>);

impl std::ops::Deref for Testing {
    type Target = [String];

    fn deref(&self) -> &[String] {
        &self.0
    }
}

impl Testing {
    fn statuses(conn: &mut Connection, jira: &dyn JiraRest, now: i64) -> Vec<String> {
        let kept: Value = keep::Keep::on(conn)
            .serve_get(KEPT)
            .ok()
            .flatten()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        let fresh =
            kept["site"] == jira.site() && kept["at"].as_i64().is_some_and(|at| now - at < DAY);
        let names = if fresh {
            kept["names"].clone()
        } else {
            match jira.get("/rest/api/3/status") {
                Ok(listed) => {
                    let names: Vec<&str> = listed
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|one| one["name"].as_str())
                        .collect();
                    let put = json!({"site": jira.site(), "at": now, "names": names});
                    let _ = keep::Keep::on(conn).serve_put(KEPT, &put.to_string());
                    put["names"].clone()
                }
                Err(_) => kept["names"].clone(),
            }
        };
        names
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|one| one.as_str().map(String::from))
            .collect()
    }

    pub fn given(state_dir: &StateDir) -> Self {
        Self(
            Settings::of(state_dir).setting("tickets")["testing_statuses"]
                .as_str()
                .unwrap_or("")
                .split(',')
                .map(|name| name.trim().to_string())
                .filter(|name| !name.is_empty())
                .collect(),
        )
    }

    pub fn read(state_dir: &StateDir, conn: &mut Connection, jira: &dyn JiraRest) -> Self {
        let extra = Self::given(state_dir);
        let mut found: Vec<String> = Vec::new();
        for name in Self::statuses(conn, jira, clock::now()) {
            if extra.named(&name) && !found.iter().any(|one| one.eq_ignore_ascii_case(&name)) {
                found.push(name);
            }
        }
        Self(found)
    }

    pub fn named(&self, name: &str) -> bool {
        let text = name.trim().to_lowercase();
        !text.is_empty()
            && (text.contains("test")
                || text
                    .split(|c: char| !c.is_alphanumeric())
                    .any(|word| word == "qa")
                || self.0.iter().any(|one| one.to_lowercase() == text))
    }

    pub fn delivered(&self, name: &str) -> bool {
        let text = name.trim().to_lowercase();
        self.named(name) || text.contains("deployed") || text.contains("verified")
    }

    pub fn jql(&self) -> String {
        const MINE: &str = "assignee = currentUser()";
        if self.0.is_empty() {
            return format!("{MINE} ORDER BY Rank ASC");
        }
        let list: Vec<String> = self.0.iter().map(|one| quoted(one)).collect();
        format!(
            "{MINE} OR (assignee was currentUser() AND status in ({})) ORDER BY Rank ASC",
            list.join(", ")
        )
    }
}

fn quoted(name: &str) -> String {
    format!("\"{}\"", name.replace('\\', "\\\\").replace('"', "\\\""))
}

#[cfg(test)]
#[path = "tests/testing.rs"]
mod tests;
