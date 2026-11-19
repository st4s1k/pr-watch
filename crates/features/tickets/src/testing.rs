//! A ticket in testing stays yours, whoever has it now: a tester takes it, the work is still yours (the maintainer,
//! 2026-10-15). A testing status has "test" or "QA" in its name (In Testing, Ready for QA), or Settings › Tickets'
//! Testing statuses names it (`tickets.testing_statuses`, names split by commas, case ignored). The search reads your
//! tickets and those you had that are in a testing status now. Jira's status names are asked once a day and kept.
use prw_core::clock;
use prw_core::config::Settings;
use prw_core::jira::Jira;
use prw_core::keep;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use serde_json::{json, Value};

const KEPT: &str = "tickets-statuses";
const DAY: i64 = 86_400;

/// The testing statuses, as typed in Settings or as Jira spells them: names, each once.
pub struct Testing(Vec<String>);

impl std::ops::Deref for Testing {
    type Target = [String];

    fn deref(&self) -> &[String] {
        &self.0
    }
}

impl Testing {
    /// Jira's status names of `site`, kept for a day.
    fn statuses(conn: &mut Connection, jira: &Jira, now: i64) -> Vec<String> {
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
                Err(_) => kept["names"].clone(), // the search goes on with what was kept
            }
        };
        names
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|one| one.as_str().map(String::from))
            .collect()
    }

    /// The names Settings › Tickets' Testing statuses gives, as typed: "Verify, UAT" is ["Verify", "UAT"].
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

    /// The testing statuses of the site, each once as Jira spells it. A name in Settings that Jira has no status of
    /// stays out: the search would fail on it.
    pub fn read(state_dir: &StateDir, conn: &mut Connection, jira: &Jira) -> Self {
        let extra = Self::given(state_dir);
        let mut found: Vec<String> = Vec::new();
        for name in Self::statuses(conn, jira, clock::now()) {
            if extra.named(&name) && !found.iter().any(|one| one.eq_ignore_ascii_case(&name)) {
                found.push(name);
            }
        }
        Self(found)
    }

    /// True for a status name of testing: "test" in it, "QA" as a word, or one of these names.
    pub fn named(&self, name: &str) -> bool {
        let text = name.trim().to_lowercase();
        !text.is_empty()
            && (text.contains("test")
                || text
                    .split(|c: char| !c.is_alphanumeric())
                    .any(|word| word == "qa")
                || self.0.iter().any(|one| one.to_lowercase() == text))
    }

    /// True for a status name of delivered work: a testing one (`named`), or one that says "deployed" or "verified"
    /// (Deployed on DEV, Verified on Dev, Verified on Stage). Only a row's words use it: such a ticket's PR may be one
    /// this store never kept (it merged before the store began), so the status is all there is to go by.
    pub fn delivered(&self, name: &str) -> bool {
        let text = name.trim().to_lowercase();
        self.named(name) || text.contains("deployed") || text.contains("verified")
    }

    /// My tickets' search: your tickets, and those you had that are in a testing status now, in Jira's rank.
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
