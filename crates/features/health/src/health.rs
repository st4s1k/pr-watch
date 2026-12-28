use std::fmt::Write as _;
use std::path::PathBuf;
use std::sync::Mutex;

use prw_answers::health::{Check, Health as HealthAnswer, HealthProblem, HealthReport};
use prw_core::githost::GitHost;
use prw_core::sessions::Sessions;
use prw_store::registry::Registry;
use prw_types::statedir::StateDir;
use prw_types::{clock, uncounted};
use serde_json::Value;

use crate::changed::Changed;
use crate::flow::Flow;
use crate::github::{Remote, RemoteLook};
use crate::lines::Line;
use crate::local::{Local, RoundState};
use crate::missed::Missed;
use crate::problem::{Error, Problem};
use crate::truth::Truth;

const RULES: [(&str, &str, &str); 16] = [
    (
        "github",
        "GitHub",
        "Check your GitHub token in Settings › Accounts.",
    ),
    (
        "config",
        "Config",
        "Fix config.json, or restore config.json.bak.",
    ),
    (
        "login",
        "GitHub login",
        "Paste a token for that host in Settings › Accounts.",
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
    (
        "database",
        "Database",
        "Open Logs for the reason, then start PR Watch again.",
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

fn red(problem: &Problem, name: &str, fix: &str) -> Check {
    Check {
        id: problem.id.clone(),
        level: "red".to_string(),
        name: name.to_string(),
        text: problem.line(),
        fix: problem.fix.as_deref().unwrap_or(fix).to_string(),
        sign_in: problem.sign_in.as_deref().unwrap_or("").to_string(),
        command: problem.command.as_deref().unwrap_or("").to_string(),
    }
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

    pub fn typed(&self) -> HealthReport {
        HealthReport {
            ok: true,
            green: self.green(),
            health: HealthAnswer {
                at: clock::stamp(self.at),
                when: clock::when(self.at, clock::now()),
                checks: self.checks(),
                changed: None,
            },
            problems: self
                .problems
                .iter()
                .map(|p| HealthProblem {
                    id: p.id.clone(),
                    text: p.text.clone(),
                    rule: p.rule().to_string(),
                    owner: p.owner().to_string(),
                    since: p.since.map(clock::stamp),
                    detail: p.detail.clone(),
                    line: p.line(),
                })
                .collect(),
        }
    }

    pub fn json(&self) -> Value {
        serde_json::to_value(self.typed()).unwrap_or(Value::Null)
    }

    fn checks(&self) -> Vec<Check> {
        let mut shown: Vec<Check> = Vec::new();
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
                shown.push(Check {
                    id: one.id.clone(),
                    level: level.to_string(),
                    name: one.name.clone(),
                    text: text.to_string(),
                    fix: fix.to_string(),
                    sign_in: sign_in.to_string(),
                    command: command.to_string(),
                });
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

    pub fn late(state_dir: &StateDir, registry: &Registry) -> Result<Vec<Problem>, Error> {
        Flow {
            state_dir,
            registry,
        }
        .late()
    }

    pub fn check(
        state_dir: &StateDir,
        registry: &Registry,
        account: Result<&dyn GitHost, &str>,
        sessions: &dyn Sessions,
        update_warning: impl FnOnce(&StateDir) -> Option<String>,
    ) -> Health {
        uncounted::tick();
        let at = clock::now();
        let here = Local { state_dir };
        if let Some(broken) = here.config() {
            return Health {
                problems: vec![broken],
                at,
                listed: Vec::new(),
            };
        }
        let (mut remote_look, local) = std::thread::scope(|scope| {
            let remote = scope.spawn(move || match account {
                Ok(account) => Remote { state_dir, account }.look(),
                Err(why) => RemoteLook {
                    problems: vec![Problem::new("github", why.to_string())],
                    ..RemoteLook::default()
                },
            });
            let mut unread: Option<Error> = None;
            let mut read = |answer: Result<Vec<Problem>, Error>| {
                answer.unwrap_or_else(|why| {
                    unread.get_or_insert(why);
                    Vec::new()
                })
            };
            let mut local: Vec<Problem> = here.folder().into_iter().collect();
            local.extend(here.last_check());
            local.extend(here.checks_stopped());
            local.extend(read(here.sessions(sessions)));
            local.extend(read(here.waits()));
            local.extend(read(here.errors()));
            local.extend(here.claude());
            local.extend(here.agy_telemetry());
            local.extend(read(Self::late(state_dir, registry)));
            local.extend(read(
                Missed {
                    state_dir,
                    registry,
                }
                .missed(),
            ));
            local.extend(read(
                Truth {
                    state_dir,
                    registry,
                }
                .truth(),
            ));
            local.extend(read(Problem::refused(state_dir)));
            local.extend(unread.map(|why| {
                Problem::new("database", format!("The database could not be read: {why}"))
            }));
            (remote.join().unwrap_or_default(), local)
        });
        remote_look.problems.extend(local);
        let listed = Line::listed(
            state_dir,
            &remote_look.problems,
            &remote_look.unreached,
            update_warning,
        );
        Health {
            problems: remote_look.problems,
            at,
            listed,
        }
    }

    fn cached(state_dir: &StateDir, round: &RoundState, now: i64) -> Option<HealthReport> {
        let kept = LAST.lock().ok()?.clone()?;
        if kept.state_dir.as_path() != &**state_dir {
            return None;
        }
        let keep = round.running || (kept.round_end == round.end && !kept.expired(state_dir, now));
        if !keep {
            return None;
        }
        let mut report = kept.report;
        report.health.when = clock::when(kept.at, now);
        report.health.changed = None;
        Some(report)
    }

    pub fn answer_typed(
        state_dir: &StateDir,
        registry: &Registry,
        account: Result<&dyn GitHost, &str>,
        sessions: &dyn Sessions,
        update_warning: impl FnOnce(&StateDir) -> Option<String>,
        fresh: bool,
    ) -> HealthReport {
        if !fresh {
            let now = clock::now();
            let round = Local { state_dir }.round_state(now);
            if let Some(report) = Self::cached(state_dir, &round, now) {
                return report;
            }
        }
        let _guard = CHECKING
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let now = clock::now();
        let round = Local { state_dir }.round_state(now);
        if !fresh {
            if let Some(report) = Self::cached(state_dir, &round, now) {
                return report;
            }
        }
        let before = LAST.lock().ok().and_then(|last| last.clone());
        let same_dir = before
            .as_ref()
            .is_some_and(|kept| kept.state_dir.as_path() == &**state_dir);
        let checked = Self::check(state_dir, registry, account, sessions, update_warning);
        let at = checked.at;
        let mut found = checked.typed();
        if let Ok(mut last) = LAST.lock() {
            *last = Some(Kept {
                state_dir: state_dir.to_path_buf(),
                round_end: round.end,
                at,
                report: found.clone(),
            });
        }
        if fresh && same_dir {
            if let Some(before) = before {
                found.health.changed = Some(Changed::between_checks(
                    &before.report.health.checks,
                    &found.health.checks,
                ));
            }
        }
        found
    }

    pub fn clear_cache() {
        if let Ok(mut last) = LAST.lock() {
            *last = None;
        }
    }
}

#[derive(Clone)]
struct Kept {
    state_dir: PathBuf,
    round_end: Option<i64>,
    at: i64,
    report: HealthReport,
}

impl Kept {
    fn expired(&self, state_dir: &StateDir, now: i64) -> bool {
        let interval = prw_loop::Timing::read(state_dir).secs(clock::local_minutes(now));
        let ttl = i64::try_from(interval)
            .unwrap_or(i64::MAX)
            .saturating_mul(2);
        interval > 0 && now - self.at > ttl
    }
}

static LAST: Mutex<Option<Kept>> = Mutex::new(None);
static CHECKING: Mutex<()> = Mutex::new(());
