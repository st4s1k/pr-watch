//! The health answer: each rule, the checks run for it, and the last answer kept for the tab.
use std::sync::Mutex;

use prw_core::clock;
use prw_core::statedir::StateDir;
use prw_core::table::Registry;
use serde_json::{json, Value};

use crate::changed::Changed;
use crate::flow::Flow;
use crate::github::Remote;
use crate::lines::Line;
use crate::local::Local;
use crate::missed::Missed;
use crate::problem::Problem;
use crate::truth::Truth;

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
    listed: Vec<Line>,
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
            "ok": true, "green": self.green(), "at": clock::stamp(self.at), "when": clock::when(self.at, clock::now()),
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

    pub fn check(
        state_dir: &StateDir,
        registry: &Registry,
        update_warning: UpdateWarning,
    ) -> Health {
        let at = clock::now();
        let here = Local { state_dir };
        if let Some(broken) = here.config() {
            return Health {
                problems: vec![broken],
                at,
                listed: Vec::new(),
            };
        }
        // gh is the slow probe: it runs beside the local ones, not before them.
        let (mut problems, local) = std::thread::scope(|scope| {
            let remote = scope.spawn(|| Remote { state_dir }.problems());
            let mut local: Vec<Problem> = here.folder().into_iter().collect();
            local.extend(here.last_check());
            local.extend(here.sessions());
            local.extend(here.waits());
            local.extend(here.errors());
            local.extend(here.claude());
            local.extend(
                Flow {
                    state_dir,
                    registry,
                }
                .late(),
            );
            local.extend(
                Missed {
                    state_dir,
                    registry,
                }
                .missed(),
            );
            local.extend(
                Truth {
                    state_dir,
                    registry,
                }
                .truth(),
            );
            local.extend(Problem::refused(state_dir));
            (remote.join().unwrap_or_default(), local)
        });
        problems.extend(local);
        let listed = Line::listed(state_dir, &problems, update_warning);
        Health {
            problems,
            at,
            listed,
        }
    }

    /// The page's answer: the last result at once (it carries its time in `at`); a new run only when `fresh` or when
    /// there is none yet. A new run that has a result before it says what moved, as `changed` (`Changed::between`); the
    /// kept result does not carry it, so only the press that ran the check is told.
    pub fn answer(
        state_dir: &StateDir,
        registry: &Registry,
        update_warning: UpdateWarning,
        fresh: bool,
    ) -> Value {
        let before = LAST.lock().ok().and_then(|last| last.clone());
        if let (false, Some(last)) = (fresh, &before) {
            return last.clone();
        }
        let mut found = Self::check(state_dir, registry, update_warning).json();
        if let Ok(mut last) = LAST.lock() {
            *last = Some(found.clone());
        }
        if let Some(before) = before {
            found["changed"] = Changed::between(&before, &found).into();
        }
        found
    }
}

/// What the Updates line warns of, told by the caller: the last look's failure, or None.
pub type UpdateWarning = fn(&StateDir) -> Option<String>;

static LAST: Mutex<Option<Value>> = Mutex::new(None);
