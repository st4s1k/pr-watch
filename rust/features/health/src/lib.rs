//! Health: "am I healthy?" as one answer, green or one line per problem. GitHub's login per host and each repo, the
//! state folder's size, the config, the last check, the sessions and the errors that need you. A config that does not
//! parse gives only its own line.
mod claude;
mod flow;
mod github;
mod local;
mod missed;
mod truth;

use std::path::Path;
use std::sync::Mutex;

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

/// Each rule in the order the tab lists it: its id, its name and what to do when it is red.
const RULES: [(&str, &str, &str); 13] = [
    ("gh", "GitHub CLI", "Install gh from cli.github.com."),
    (
        "config",
        "Config",
        "Fix config.json, or restore config.json.bak.",
    ),
    (
        "login",
        "GitHub login",
        "Run gh auth login for that host in a terminal.",
    ),
    (
        "repo",
        "Repos",
        "Check the repo's name and that your gh login can read it.",
    ),
    (
        "claude",
        "Claude Code",
        "Run claude auth login in a terminal.",
    ),
    (
        "folder",
        "State folder",
        "Clear old logs and backups in the state folder.",
    ),
    ("check", "Last check", "Open Logs for the failed step."),
    (
        "session",
        "Sessions",
        "End the session that nothing of PR Watch owns.",
    ),
    (
        "waits",
        "Waiting sessions",
        "Answer the session that waits for PR Watch.",
    ),
    ("error", "Errors", "Open Errors and read the oldest one."),
    (
        "late",
        "Late moves",
        "Open the card that stays in this state.",
    ),
    (
        "missed",
        "Missed moves",
        "Open the card whose next move did not come.",
    ),
    (
        "truth",
        "State against the world",
        "Open the card whose state GitHub or Jira contradicts.",
    ),
];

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
            "checks": self.checks(),
            "problems": self.problems.iter().map(|p| json!({"id": p.id, "text": p.text, "rule": p.rule(), "owner": p.owner(), "since": p.since.map(clock::stamp), "detail": p.detail, "line": p.line()})).collect::<Vec<_>>(),
        })
    }

    /// What the Health tab lists: for each rule its red lines, or one green line when nothing is wrong.
    fn checks(&self) -> Vec<Value> {
        let mut shown: Vec<Value> = Vec::new();
        for (rule, name, fix) in RULES {
            let found: Vec<&Problem> = self.problems.iter().filter(|p| p.rule() == rule).collect();
            if found.is_empty() {
                shown.push(
                    json!({"id": rule, "level": "green", "name": name, "text": "ok", "fix": ""}),
                );
            }
            shown.extend(found.iter().map(
                |p| json!({"id": p.id, "level": "red", "name": name, "text": p.line(), "fix": fix}),
            ));
        }
        shown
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
    // gh is the slow probe: it runs beside the local ones, not before them.
    let (mut problems, local) = std::thread::scope(|scope| {
        let remote = scope.spawn(|| github::problems(state_dir));
        let mut local: Vec<Problem> = local::folder(state_dir).into_iter().collect();
        local.extend(local::last_check(state_dir));
        local.extend(local::sessions(state_dir));
        local.extend(local::waits(state_dir));
        local.extend(local::errors(state_dir));
        local.extend(claude::problem(state_dir));
        local.extend(flow::late(state_dir, registry));
        local.extend(missed::missed(state_dir, registry));
        local.extend(truth::truth(state_dir, registry));
        (remote.join().unwrap_or_default(), local)
    });
    problems.extend(local);
    Health { problems, at }
}

static LAST: Mutex<Option<Value>> = Mutex::new(None);

/// The page's answer: the last result at once (it carries its time in `at`); a new run only when `fresh` or when
/// there is none yet.
pub fn answer(state_dir: &Path, registry: &Registry, fresh: bool) -> Value {
    if !fresh {
        if let Some(last) = LAST.lock().ok().and_then(|last| last.clone()) {
            return last;
        }
    }
    let found = check(state_dir, registry).json();
    if let Ok(mut last) = LAST.lock() {
        *last = Some(found.clone());
    }
    found
}
