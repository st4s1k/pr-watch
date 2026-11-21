//! The cover over the PR list when no watched repo could be read from GitHub: why it failed, when the cards were last
//! read, and whether a check is running or Retry is offered. Ported from `dashboard/ui/cover/cover.js`.
use prw_core::clock;
use serde_json::{json, Value};

use crate::mineentry::{list, text, truthy};

/// The cover over the PR list.
pub struct Cover;

impl Cover {
    /// `{line, sub, retry, spin}` when every watched repo failed to read and nothing is loading, else `None`.
    pub fn of(answer: &Value, now: i64) -> Option<Value> {
        if truthy(&answer["loading"]) || !Self::read_failed(answer) {
            return None;
        }
        let github = &answer["github"];
        let watcher = &answer["watcher"];
        let last = match github["asOf"].as_str().and_then(clock::parse) {
            Some(at) => format!(
                "last read {} ({})",
                clock::when(at, now),
                clock::span((now - at).max(0))
            ),
            None => "no cards read yet".to_string(),
        };
        let hosts: Vec<&str> = list(&github["hosts"])
            .iter()
            .filter_map(Value::as_str)
            .filter(|host| !host.is_empty())
            .collect();
        let hosts = if hosts.is_empty() {
            "GitHub".to_string()
        } else {
            hosts.join(", ")
        };
        let kind = match text(&github["kind"]) {
            "" => "error",
            other => other,
        };
        let line = match kind {
            "offline" => format!("Can't reach {hosts} · VPN or network?"),
            "auth" => format!("gh is not logged in for {hosts}"),
            "down" => format!("{hosts} is down"),
            "rate" => "GitHub's rate limit used up · goes on once it resets".to_string(),
            "repo" => "Repo not found or no access".to_string(),
            _ => "The check could not read GitHub".to_string(),
        };
        if truthy(&watcher["checking"]) {
            return Some(json!({
                "line": line,
                "sub": format!("checking again now · {last}"),
                "retry": false,
                "spin": true,
            }));
        }
        let next = if watcher["interval"].as_i64() == Some(0) {
            "press Check now"
        } else {
            "checked again at the next check"
        };
        Some(json!({
            "line": line,
            "sub": format!("{next} · {last}"),
            "retry": true,
            "spin": false,
        }))
    }

    /// True when at least one repo is watched and every watched repo has an `error`.
    fn read_failed(answer: &Value) -> bool {
        let repos = list(&answer["repos"]);
        !repos.is_empty() && repos.iter().all(|repo| truthy(&repo["error"]))
    }
}

#[cfg(test)]
#[path = "tests/cover.rs"]
mod tests;
