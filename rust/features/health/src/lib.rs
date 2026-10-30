//! Health: "am I healthy?" as one answer, green or one line per problem. GitHub's login per host and each repo, the
//! state folder's size, the config, the last check, the sessions and the errors that need you. A config that does not
//! parse gives only its own line.
mod github;
mod local;

use std::path::Path;

use prw_core::clock;
use serde_json::{json, Value};

/// One thing wrong: a stable id and a plain line.
pub struct Problem {
    pub id: String,
    pub text: String,
}

impl Problem {
    pub fn new(id: &str, text: String) -> Problem {
        Problem {
            id: id.into(),
            text,
        }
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
            "problems": self.problems.iter().map(|p| json!({"id": p.id, "text": p.text})).collect::<Vec<_>>(),
        })
    }

    pub fn text(&self) -> String {
        if self.green() {
            return "PR Watch: green\n".into();
        }
        self.problems
            .iter()
            .map(|problem| format!("{}\n", problem.text))
            .collect()
    }
}

pub fn check(state_dir: &Path) -> Health {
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
    problems.extend(local::errors(state_dir));
    Health { problems, at }
}
