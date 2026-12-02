use prw_core::claudenet::{self, ClaudeNet};
use prw_core::config::Settings;
use prw_core::session::sessionhost::SessionHost;
use std::fs;
use std::path::Path;

use prw_core::statedir::StateDir;
use prw_core::{clock, store};
use prw_errors::Record;

use crate::problem::Problem;

const LIMIT_MB: u64 = 1024;
const OTHER_FIX: &str = "Open Logs.";
const NOT_COUNTED: [&str; 2] = ["checkouts", "hosts"];
const WAIT_MINUTES: i64 = 30;
const ERROR_MINUTES: i64 = 60;
const SEEN_MINUTES: i64 = 30;
const STOPPED_MINUTES: i64 = 30;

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

pub(crate) struct Local<'a> {
    pub(crate) state_dir: &'a StateDir,
}

impl Local<'_> {
    pub(crate) fn config(&self) -> Option<Problem> {
        let state_dir = self.state_dir;
        let file = state_dir.config();
        let text = match fs::read_to_string(&file) {
            Ok(text) => text,
            Err(_) => return Some(Problem::new("config", "config.json is not there".into())),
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

    pub(crate) fn checks_stopped(&self) -> Option<Problem> {
        let state_dir = self.state_dir;
        let round = prw_loop::Steps::new(state_dir).shown();
        let end = round["endedAt"]
            .as_str()
            .or_else(|| round["last"]["endedAt"].as_str())
            .and_then(clock::parse)?;
        let now = clock::now();
        let timing = prw_loop::Timing::read(state_dir);
        let (then, here) = (
            timing.secs(clock::local_minutes(end)),
            timing.secs(clock::local_minutes(now)),
        );
        if then == 0 || here == 0 {
            return None;
        }
        let allowed =
            (i64::try_from(then.max(here)).unwrap_or(i64::MAX / 2) * 2).max(STOPPED_MINUTES * 60);
        (now - end > allowed).then(|| {
            Problem::new(
                "check:stopped",
                format!(
                    "the checks stopped: the last one ended over {} min ago",
                    allowed / 60
                ),
            )
            .since(end, "")
        })
    }

    pub(crate) fn sessions(&self) -> Vec<Problem> {
        let state_dir = self.state_dir;
        let Ok(conn) = store::open(&state_dir.db()) else {
            return Vec::new();
        };
        prw_sessions::view::View::of(&SessionHost::new(state_dir), &conn)
            .sheet()
            .unwrap_or_default()
            .iter()
            .filter(|one| one["rogue"] == true)
            .map(|one| {
                let id = one["id"].as_str().unwrap_or("");
                Problem::new(
                    &format!("session:{id}"),
                    format!("session {id} runs and nothing of PR Watch owns it"),
                )
            })
            .collect()
    }

    pub(crate) fn waits(&self) -> Vec<Problem> {
        let state_dir = self.state_dir;
        let Ok(conn) = store::open(&state_dir.db()) else {
            return Vec::new();
        };
        let now = clock::now();
        prw_sessions::record::Record::live(&conn)
            .unwrap_or_default()
            .iter()
            .filter(|one| {
                one.line.on.eq_ignore_ascii_case("pr watch")
                    && now - one.line.at > WAIT_MINUTES * 60
            })
            .map(|one| {
                Problem::new(
                    &format!("waits:{}", one.id),
                    format!("session {} waits for PR Watch", one.id),
                )
                .since(one.line.at, &one.line.waits)
            })
            .collect()
    }

    pub(crate) fn errors(&self) -> Vec<Problem> {
        let state_dir = self.state_dir;
        let Ok(conn) = store::open(&state_dir.db()) else {
            return Vec::new();
        };
        let now = clock::now();
        let records: Vec<Record> = prw_errors::Record::list(&conn, false).unwrap_or_default();
        records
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
            .collect()
    }

    pub(crate) fn claude(&self) -> Option<Problem> {
        ClaudeNet::new(self.state_dir).login_problem().map(|why| {
            let problem = Problem::new("background", format!("Claude Code cannot be used: {why}"));
            if claudenet::is_logged_out(&why) {
                problem
            } else {
                problem.with_fix(OTHER_FIX)
            }
        })
    }
}

#[cfg(test)]
#[path = "tests/local.rs"]
mod tests;
