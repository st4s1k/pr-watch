use prw_answers::myprs::Cover as CoverAnswer;
use prw_types::clock;
use serde_json::Value;

use crate::mineentry::{list, text, truthy};

pub struct Cover;

impl Cover {
    pub fn of(answer: &Value, now: i64) -> Option<Value> {
        Self::typed(answer, now).and_then(|cover| serde_json::to_value(cover).ok())
    }

    pub fn typed(answer: &Value, now: i64) -> Option<CoverAnswer> {
        let failed = Self::read_failed(answer);
        if truthy(&answer["loading"]) || (!failed && !Self::all_slow(answer)) {
            return None;
        }
        let github = &answer["github"];
        let watcher = &answer["watcher"];
        let as_of = github["asOf"].as_str().or_else(|| {
            list(&answer["repos"])
                .iter()
                .filter_map(|repo| repo["asOf"].as_str())
                .min()
        });
        let last = match as_of.and_then(clock::parse) {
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
        let kind = if failed {
            match text(&github["kind"]) {
                "" => "error",
                other => other,
            }
        } else {
            "slow"
        };
        let until = clock::parse(text(&github["until"])).map(|at| clock::when(at, now));
        let line = match kind {
            "offline" => format!("Can't reach {hosts} · VPN or network?"),
            "auth" => format!("GitHub is not signed in for {hosts}"),
            "down" => format!("{hosts} is down"),
            "slow" => "GitHub is slow".to_string(),
            "rate" => match until {
                Some(when) => format!("GitHub's rate limit used up · goes on at {when}"),
                None => "GitHub's rate limit used up · goes on once it resets".to_string(),
            },
            "pause" => match until {
                Some(when) => format!("GitHub asks for a pause · goes on at {when}"),
                None => "GitHub asks for a pause".to_string(),
            },
            "repo" => "Repo not found or no access".to_string(),
            _ => "The check could not read GitHub".to_string(),
        };
        if truthy(&watcher["checking"]) {
            return Some(CoverAnswer {
                line,
                sub: format!("checking again now · {last}"),
                retry: false,
                spin: true,
            });
        }
        let next = if truthy(&watcher["manual"]) {
            "press Check now"
        } else {
            "checked again at the next check"
        };
        Some(CoverAnswer {
            line,
            sub: format!("{next} · {last}"),
            retry: true,
            spin: false,
        })
    }

    fn read_failed(answer: &Value) -> bool {
        let repos = list(&answer["repos"]);
        !repos.is_empty() && repos.iter().all(|repo| truthy(&repo["error"]))
    }

    fn all_slow(answer: &Value) -> bool {
        let repos = list(&answer["repos"]);
        !repos.is_empty() && repos.iter().all(|repo| truthy(&repo["slow"]))
    }
}

#[cfg(test)]
#[path = "tests/cover.rs"]
mod tests;
