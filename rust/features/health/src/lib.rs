//! Health: "am I healthy?" as one answer, green or one line per problem. GitHub's login per host and each repo, the
//! state folder's size, the config, the last check, the sessions and the errors that need you. A config that does not
//! parse gives only its own line.
mod flow;
mod github;
mod local;

use std::path::Path;

use prw_core::clock;
use prw_core::table::Registry;
use serde_json::{json, Value};

/// One thing wrong: a stable id (its rule first, `rule:what`), what is wrong, since when and the detail if any.
pub struct Problem {
    pub id: String,
    pub text: String,
    pub since: Option<i64>,
    pub detail: String,
}

impl Problem {
    pub fn new(id: &str, text: String) -> Problem {
        Problem {
            id: id.into(),
            text,
            since: None,
            detail: String::new(),
        }
    }

    pub fn since(self, at: i64, detail: &str) -> Problem {
        Problem {
            since: Some(at),
            detail: detail.into(),
            ..self
        }
    }

    /// The rule that found it: the id before its first colon.
    pub fn rule(&self) -> &str {
        self.id.split(':').next().unwrap_or_default()
    }

    /// Who must act: you for a login, else the app.
    pub fn owner(&self) -> &'static str {
        if self.rule() == "login" {
            "you"
        } else {
            "app"
        }
    }

    /// `<what>[ since HH:MM UTC][: <detail>] · <owner> · <rule>`
    pub fn line(&self) -> String {
        let since = self
            .since
            .map(|at| format!(" since {} UTC", &clock::stamp(at)[11..16]))
            .unwrap_or_default();
        let detail = if self.detail.is_empty() {
            String::new()
        } else {
            format!(": {}", self.detail)
        };
        format!(
            "{}{since}{detail} · {} · {}",
            self.text,
            self.owner(),
            self.rule()
        )
    }
}

pub struct Health {
    pub problems: Vec<Problem>,
    pub at: i64,
}

impl Health {
    pub fn green(&self) -> bool {
        self.problems.is_empty()
    }

    pub fn json(&self) -> Value {
        json!({
            "green": self.green(), "at": clock::stamp(self.at),
            "problems": self.problems.iter().map(|p| json!({"id": p.id, "text": p.text, "rule": p.rule(), "owner": p.owner(), "since": p.since.map(clock::stamp), "detail": p.detail, "line": p.line()})).collect::<Vec<_>>(),
        })
    }

    pub fn text(&self) -> String {
        if self.green() {
            return "PR Watch: green\n".into();
        }
        self.problems
            .iter()
            .map(|problem| format!("{}\n", problem.line()))
            .collect()
    }
}

pub fn check(state_dir: &Path, registry: &Registry) -> Health {
    let at = clock::now();
    if let Some(broken) = local::config(state_dir) {
        return Health {
            problems: vec![broken],
            at,
        };
    }
    let mut problems = github::problems(state_dir);
    problems.extend(local::folder(state_dir));
    problems.extend(local::last_check(state_dir));
    problems.extend(local::sessions(state_dir));
    problems.extend(local::waits(state_dir));
    problems.extend(local::errors(state_dir));
    problems.extend(flow::late(state_dir, registry));
    Health { problems, at }
}
