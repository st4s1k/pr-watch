//! Health: "am I healthy?" as one answer, green or one line per problem. GitHub's login per host and each repo, the
//! state folder's size, the config, the last check, the sessions and the errors that need you. A config that does not
//! parse gives only its own line.
mod claude;
mod flow;
mod github;
mod lines;
mod local;
mod missed;
mod truth;

use std::sync::Mutex;

use prw_core::clock;
use prw_core::statedir::StateDir;
use prw_core::table::Registry;
use serde_json::{json, Value};

/// One thing wrong: a stable id (its rule first, `rule:what`), what is wrong, since when and the detail if any.
pub struct Problem {
    pub id: String,
    pub text: String,
    pub since: Option<i64>,
    pub detail: String,
    /// A fix of its own, where the rule's fix does not fit this one.
    pub fix: Option<&'static str>,
}

impl Problem {
    pub fn new(id: &str, text: String) -> Problem {
        Problem {
            id: id.into(),
            text,
            since: None,
            detail: String::new(),
            fix: None,
        }
    }

    pub fn with_fix(self, fix: &'static str) -> Problem {
        Problem {
            fix: Some(fix),
            ..self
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
            .map(|at| format!(" since {}", since_words(at)))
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

/// `HH:MM UTC` for today, `YYYY-MM-DD HH:MM UTC` for another day.
pub(crate) fn since_words(at: i64) -> String {
    let stamp = clock::stamp(at);
    let time = &stamp[11..16];
    if clock::day(at) == clock::day(clock::now()) {
        format!("{time} UTC")
    } else {
        format!("{} {time} UTC", &stamp[..10])
    }
}

/// Each rule in the order the tab lists it: its id, its name and what to do when it is red.
const RULES: [(&str, &str, &str); 14] = [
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
        "background",
        "Background reviews",
        "Run claude auth login in a terminal.",
    ),
    (
        "state",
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
    (
        "refused",
        "Refused rebases",
        "Open the card: the reason names who holds the PR.",
    ),
];

fn red(problem: &Problem, name: &str, fix: &str) -> Value {
    json!({"id": problem.id, "level": "red", "name": name, "text": problem.line(), "fix": problem.fix.unwrap_or(fix)})
}

pub struct Health {
    pub problems: Vec<Problem>,
    pub at: i64,
    listed: Vec<lines::Line>,
}

/// What to do when the rule is red.
pub(crate) fn fix_of(rule: &str) -> &'static str {
    RULES
        .iter()
        .find(|(id, _, _)| *id == rule)
        .map_or("", |(_, _, fix)| fix)
}

impl Health {
    pub fn green(&self) -> bool {
        self.problems.is_empty()
    }

    pub fn json(&self) -> Value {
        json!({
            "ok": true, "green": self.green(), "at": clock::stamp(self.at),
            "checks": self.checks(),
            "problems": self.problems.iter().map(|p| json!({"id": p.id, "text": p.text, "rule": p.rule(), "owner": p.owner(), "since": p.since.map(clock::stamp), "detail": p.detail, "line": p.line()})).collect::<Vec<_>>(),
        })
    }

    /// What the Health tab lists: each listed check green (or amber with its warning) or red with its lines, then the
    /// red lines of the rules that list nothing while all is well.
    fn checks(&self) -> Vec<Value> {
        let mut shown: Vec<Value> = Vec::new();
        for one in &self.listed {
            let found: Vec<&Problem> = self.problems.iter().filter(|p| p.id == one.id).collect();
            if found.is_empty() {
                let (level, text) = match &one.warning {
                    Some(why) => ("amber", why.as_str()),
                    None => ("green", "ok"),
                };
                shown.push(
                    json!({"id": one.id, "level": level, "name": one.name, "text": text, "fix": if level == "green" { "" } else { one.fix }}),
                );
            }
            shown.extend(found.iter().map(|p| red(p, &one.name, one.fix)));
        }
        for (rule, name, fix) in RULES {
            let listed = |p: &&Problem| self.listed.iter().any(|one| one.id == p.id);
            shown.extend(
                self.problems
                    .iter()
                    .filter(|p| p.rule() == rule && !listed(p))
                    .map(|p| red(p, name, fix)),
            );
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

/// What the Updates line warns of, told by the caller: the last look's failure, or None.
pub type UpdateWarning = fn(&StateDir) -> Option<String>;

pub fn check(state_dir: &StateDir, registry: &Registry, update_warning: UpdateWarning) -> Health {
    let at = clock::now();
    if let Some(broken) = local::config(state_dir) {
        return Health {
            problems: vec![broken],
            at,
            listed: Vec::new(),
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
        local.extend(Problem::refused(state_dir));
        (remote.join().unwrap_or_default(), local)
    });
    problems.extend(local);
    let listed = lines::listed(state_dir, &problems, update_warning);
    Health {
        problems,
        at,
        listed,
    }
}

static LAST: Mutex<Option<Value>> = Mutex::new(None);

/// The page's answer: the last result at once (it carries its time in `at`); a new run only when `fresh` or when
/// there is none yet.
pub fn answer(
    state_dir: &StateDir,
    registry: &Registry,
    update_warning: UpdateWarning,
    fresh: bool,
) -> Value {
    if !fresh {
        if let Some(last) = LAST.lock().ok().and_then(|last| last.clone()) {
            return last;
        }
    }
    let found = check(state_dir, registry, update_warning).json();
    if let Ok(mut last) = LAST.lock() {
        *last = Some(found.clone());
    }
    found
}
