use prw_core::cli::providers::Providers;
use prw_core::cli::Cli;
use prw_core::config::Settings;
use prw_core::sessions::Sessions;
use std::fs;
use std::path::Path;

use prw_errors::Record;
use prw_store::store;
use prw_types::statedir::StateDir;
use prw_types::{clock, uncounted};

use crate::problem::{Error, Problem};

const LIMIT_MB: u64 = 1024;
const OTHER_FIX: &str = "Open Logs.";
const NOT_COUNTED: [&str; 2] = ["checkouts", "hosts"];
const WAIT_MINUTES: i64 = 30;
const ERROR_MINUTES: i64 = 60;
const SEEN_MINUTES: i64 = 30;

fn size(folder: &Path, skip: &[&str]) -> u64 {
    fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| {
            let path = entry.path();
            match entry.metadata() {
                Ok(meta) if meta.is_dir() => {
                    if skip.iter().any(|name| entry.file_name() == *name) {
                        0
                    } else {
                        size(&path, &[])
                    }
                }
                Ok(meta) => meta.len(),
                Err(_) => 0,
            }
        })
        .sum()
}

pub(crate) struct RoundState {
    pub(crate) end: Option<i64>,
    pub(crate) running: bool,
}

pub(crate) struct Local<'a> {
    pub(crate) state_dir: &'a StateDir,
}

impl Local<'_> {
    pub(crate) fn config(&self) -> Option<Problem> {
        let state_dir = self.state_dir;
        let file = state_dir.config();
        let Ok(text) = fs::read_to_string(&file) else {
            return Some(Problem::new("config", "config.json is not there".into()));
        };
        serde_json::from_str::<serde_json::Value>(&text)
            .err()
            .map(|why| Problem::new("config", format!("config.json does not parse: {why}")))
    }

    pub(crate) fn folder(&self) -> Option<Problem> {
        let state_dir = self.state_dir;
        let limit = Settings::of(state_dir)
            .setting("state_limit_mb")
            .as_u64()
            .unwrap_or(LIMIT_MB);
        let used = size(state_dir, &NOT_COUNTED) / (1024 * 1024);
        (used > limit).then(|| {
            Problem::new(
                "state",
                format!("the state folder is {used} MB, over its limit of {limit} MB"),
            )
        })
    }

    pub(crate) fn last_check(&self) -> Vec<Problem> {
        let state_dir = self.state_dir;
        let round = prw_loop::Steps::new(state_dir).shown();
        round["steps"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|step| step["state"] == "failed")
            .map(|step| {
                let (name, said) = (
                    step["name"].as_str().unwrap_or("a step"),
                    step["summary"].as_str().unwrap_or(""),
                );
                Problem::new(
                    &format!("check:{}", step["key"].as_str().unwrap_or("")),
                    format!("the last check failed at {name}: {said}"),
                )
            })
            .collect()
    }

    fn round_end_of(round: &serde_json::Value) -> Option<i64> {
        round["endedAt"]
            .as_str()
            .or_else(|| round["last"]["endedAt"].as_str())
            .and_then(clock::parse)
    }

    pub(crate) fn round_end(&self) -> Option<i64> {
        let round = prw_loop::Steps::new(self.state_dir).shown();
        Self::round_end_of(&round)
    }

    pub(crate) fn round_state(&self, now: i64) -> RoundState {
        let round = prw_loop::Steps::new(self.state_dir).shown();
        let end = Self::round_end_of(&round);
        let active_step = round.get("endedAt").is_some_and(serde_json::Value::is_null)
            && round["steps"]
                .as_array()
                .is_some_and(|steps| steps.iter().any(|step| step["state"] == "running"));
        let running = active_step
            && round["startedAt"]
                .as_str()
                .and_then(clock::parse)
                .is_none_or(|started| {
                    prw_loop::Timing::read(self.state_dir)
                        .checks_stopped_after(started, now)
                        .is_none()
                });
        RoundState { end, running }
    }

    pub(crate) fn checks_stopped(&self) -> Option<Problem> {
        let state_dir = self.state_dir;
        let end = self.round_end()?;
        let now = clock::now();
        let timing = prw_loop::Timing::read(state_dir);
        if [end, now]
            .map(clock::local_minutes)
            .iter()
            .any(|at| timing.manual(*at))
        {
            return None;
        }
        timing.checks_stopped_after(end, now).map(|allowed| {
            Problem::new(
                "check:stopped",
                format!(
                    "the checks stopped: the last one ended over {} ago",
                    clock::span(allowed)
                ),
            )
            .since(end, "")
        })
    }

    pub(crate) fn sessions(&self, sessions: &dyn Sessions) -> Result<Vec<Problem>, Error> {
        let state_dir = self.state_dir;
        let conn = store::open(&state_dir.db())?;
        Ok(prw_sessions::view::View::of(sessions, &conn)
            .rogues()?
            .iter()
            .map(|one| {
                let id = one["id"].as_str().unwrap_or("");
                Problem::new(
                    &format!("session:{id}"),
                    format!("session {id} runs and nothing of PR Watch owns it"),
                )
            })
            .collect())
    }

    pub(crate) fn waits(&self) -> Result<Vec<Problem>, Error> {
        let state_dir = self.state_dir;
        let conn = store::open(&state_dir.db())?;
        let now = clock::now();
        Ok(prw_sessions::record::Record::live(&conn)?
            .iter()
            .filter(|one| {
                one.line.on.eq_ignore_ascii_case("pr watch")
                    && uncounted::awake(one.line.at, now) > WAIT_MINUTES * 60
            })
            .map(|one| {
                Problem::new(
                    &format!("waits:{}", one.id),
                    format!("session {} waits for PR Watch", one.id),
                )
                .since(one.line.at, &one.line.waits)
            })
            .collect())
    }

    pub(crate) fn errors(&self) -> Result<Vec<Problem>, Error> {
        let state_dir = self.state_dir;
        let conn = store::open(&state_dir.db())?;
        let now = clock::now();
        let records: Vec<Record> = prw_errors::Record::list(&conn, false)?;
        Ok(records
            .iter()
            .filter(|record| {
                record.severity != "info"
                    && record.source != "health"
                    && record.recovered_at.is_none()
                    && now - record.first_seen > ERROR_MINUTES * 60
                    && now - record.last_seen <= SEEN_MINUTES * 60
            })
            .map(|record| {
                Problem::new(&format!("error:{}", record.id), record.source.clone())
                    .since(record.began(), &record.message)
            })
            .collect())
    }

    pub(crate) fn background_id(cli: Cli) -> &'static str {
        match cli {
            Cli::Claude => "background",
            Cli::Agy => "background:agy",
        }
    }

    pub(crate) fn background_problem(cli: Cli, why: &str) -> Problem {
        let id = Self::background_id(cli);
        let problem = Problem::new(id, format!("{} cannot be used: {why}", cli.name()));
        if Providers::is_logged_out(why) {
            problem
                .with_fix(format!("Run {} in a terminal.", cli.sign_in_command_text()))
                .with_sign_in(cli.word(), cli.sign_in_command_text())
        } else {
            problem.with_fix(OTHER_FIX)
        }
    }

    pub(crate) fn claude(&self) -> Vec<Problem> {
        let net = Providers::new(self.state_dir);
        if !net.background_wanted() {
            return Vec::new();
        }
        net.used_clis()
            .into_iter()
            .filter_map(|cli| {
                net.login_state_for(cli)
                    .map(|why| Self::background_problem(cli, &why))
            })
            .collect()
    }

    pub(crate) fn agy_telemetry_problem(agy_dir: Option<&Path>) -> Option<Problem> {
        let off = agy_dir
            .and_then(|dir| fs::read_to_string(dir.join("settings.json")).ok())
            .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok())
            .is_some_and(|val| {
                val.get("telemetryEnabled") == Some(&serde_json::Value::Bool(false))
            });
        (!off).then(|| {
            Problem::new(
                "telemetry",
                "Antigravity telemetry is not turned off".to_string(),
            )
        })
    }

    pub(crate) fn agy_telemetry(&self) -> Option<Problem> {
        if !Providers::new(self.state_dir)
            .used_clis()
            .contains(&Cli::Agy)
        {
            return None;
        }
        Self::agy_telemetry_problem(Cli::agy_dir().as_deref())
    }
}

#[cfg(test)]
#[path = "tests/local.rs"]
mod tests;
