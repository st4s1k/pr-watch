use std::fmt::Write as _;
use std::sync::Mutex;

use prw_core::githost::GitHost;
use prw_core::sessions::Sessions;
use prw_store::registry::Registry;
use prw_types::clock;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::changed::Changed;
use crate::flow::Flow;
use crate::github::Remote;
use crate::lines::Line;
use crate::local::Local;
use crate::missed::Missed;
use crate::problem::Problem;
use crate::truth::Truth;

const RULES: [(&str, &str, &str); 15] = [
    (
        "github",
        "GitHub",
        "Check your GitHub token in Settings › GitHub.",
    ),
    (
        "config",
        "Config",
        "Fix config.json, or restore config.json.bak.",
    ),
    (
        "login",
        "GitHub login",
        "Paste a token for that host in Settings › GitHub.",
    ),
    (
        "repo",
        "Repos",
        "Check the repo's name and that your GitHub token can read it.",
    ),
    (
        "background",
        "Background reviews",
        "Sign in to your AI provider in a terminal.",
    ),
    (
        "telemetry",
        "Antigravity telemetry",
        "Set \"telemetryEnabled\": false in ~/.gemini/antigravity-cli/settings.json.",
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
    json!({
        "id": problem.id,
        "level": "red",
        "name": name,
        "text": problem.line(),
        "fix": problem.fix.as_deref().unwrap_or(fix),
        "signIn": problem.sign_in.as_deref().unwrap_or(""),
        "command": problem.command.as_deref().unwrap_or(""),
    })
}

pub struct Health {
    pub problems: Vec<Problem>,
    pub at: i64,
    listed: Vec<Line>,
}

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

    fn checks(&self) -> Vec<Value> {
        let mut shown: Vec<Value> = Vec::new();
        for one in &self.listed {
            let found: Vec<&Problem> = self.problems.iter().filter(|p| p.id == one.id).collect();
            if found.is_empty() {
                let (level, text, fix, sign_in, command) = match &one.warning {
                    Some(why) => (
                        "amber",
                        why.as_str(),
                        one.fix.as_str(),
                        one.sign_in.as_deref().unwrap_or(""),
                        one.command.as_deref().unwrap_or(""),
                    ),
                    None => ("green", "ok", "", "", ""),
                };
                shown.push(json!({
                    "id": one.id,
                    "level": level,
                    "name": one.name,
                    "text": text,
                    "fix": fix,
                    "signIn": sign_in,
                    "command": command,
                }));
            }
            shown.extend(found.iter().map(|p| red(p, &one.name, &one.fix)));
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
            .fold(String::new(), |mut out, problem| {
                let _ = writeln!(out, "{}", problem.line());
                out
            })
    }

    pub fn check(
        state_dir: &StateDir,
        registry: &Registry,
        account: Result<&dyn GitHost, &str>,
        sessions: &dyn Sessions,
        update_warning: impl FnOnce(&StateDir) -> Option<String>,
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
        let (mut problems, local) = std::thread::scope(|scope| {
            let remote = scope.spawn(move || match account {
                Ok(account) => Remote { state_dir, account }.problems(),
                Err(why) => vec![Problem::new("github", why.to_string())],
            });
            let mut local: Vec<Problem> = here.folder().into_iter().collect();
            local.extend(here.last_check());
            local.extend(here.checks_stopped());
            local.extend(here.sessions(sessions));
            local.extend(here.waits());
            local.extend(here.errors());
            local.extend(here.claude());
            local.extend(here.agy_telemetry());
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

    pub fn answer(
        state_dir: &StateDir,
        registry: &Registry,
        account: Result<&dyn GitHost, &str>,
        sessions: &dyn Sessions,
        update_warning: impl FnOnce(&StateDir) -> Option<String>,
        fresh: bool,
    ) -> Value {
        let before = LAST.lock().ok().and_then(|last| last.clone());
        if let (false, Some(last)) = (fresh, &before) {
            return last.clone();
        }
        let mut found = Self::check(state_dir, registry, account, sessions, update_warning).json();
        if let Ok(mut last) = LAST.lock() {
            *last = Some(found.clone());
        }
        if let Some(before) = before {
            found["changed"] = Changed::between(&before, &found).into();
        }
        found
    }

    pub fn clear_cache() {
        if let Ok(mut last) = LAST.lock() {
            *last = None;
        }
    }
}

static LAST: Mutex<Option<Value>> = Mutex::new(None);
