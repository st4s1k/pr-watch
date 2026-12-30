use num_traits::ToPrimitive;
use prw_core::log::OrLog;
use prw_pr::check::{Progress, Report, Said};
use prw_store::power::{CHECK as KEY, ROW};
use prw_store::{keep, store};
use prw_types::clock;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::changes::Changes;
use crate::events::Event;
use crate::reads::Reads;
use crate::schedule::Timing;

const ORDER: [(&str, &str); 4] = [
    ("github", "Read GitHub"),
    ("act", "Act on each PR"),
    ("jira", "Read Jira"),
    ("slack", "Read Slack"),
];

const JIRA_WAIT: i64 = 120;

fn settle(round: &mut Value, now: i64) {
    let ended = round["endedAt"].as_str().and_then(clock::parse);
    let waited = ended.is_some_and(|ended| now - ended >= JIRA_WAIT);
    for one in round["steps"].as_array_mut().into_iter().flatten() {
        if waited && one["key"] == "jira" && one["state"] == "running" {
            one["state"] = json!("skipped");
            one["summary"] = json!("kept the last read");
        }
    }
}

pub fn line(text: &str, amber: bool) -> Value {
    json!({"text": text, "amber": amber})
}

fn step(key: &str, name: &str, state: &str, seconds: f64, summary: &str, lines: &[Value]) -> Value {
    json!({"key": key, "name": name, "state": state, "seconds": seconds, "summary": summary, "lines": lines})
}

pub fn took(from: i64, to: i64) -> f64 {
    ((to - from).max(0) / 100).to_f64().unwrap_or_default() / 10.0
}

fn told(round: &Value, summary: &str, end_ms: i64) -> String {
    let steps: Vec<Value> = round["steps"].as_array().cloned().unwrap_or_default();
    let from = steps
        .iter()
        .filter_map(|one| one["startedAt"].as_str())
        .filter_map(clock::parse_ms)
        .min()
        .unwrap_or(end_ms);
    let each: Vec<String> = steps
        .iter()
        .map(|one| {
            format!(
                "{} {:.1} s",
                one["name"].as_str().unwrap_or_default(),
                one["seconds"].as_f64().unwrap_or_default()
            )
        })
        .collect();
    format!(
        "{summary}, {:.1} s: {}",
        took(from, end_ms),
        each.join(", ")
    )
}

fn acted(lines: &[Said]) -> String {
    let (started, done): (Vec<&str>, Vec<&str>) = lines
        .iter()
        .map(|(text, _)| text.as_str())
        .filter(|text| !text.ends_with("nothing new") && !text.ends_with("nothing to move"))
        .partition(|text| text.ends_with(" started") || text.contains(" started · "));
    match (started.len(), done.len()) {
        (0, 0) => "nothing to do".into(),
        (0, done) => format!("{done} done"),
        (started, 0) => format!("{started} started"),
        (started, done) => format!("{started} started, {done} done"),
    }
}

pub struct Steps<'a> {
    state_dir: &'a StateDir,
}

impl<'a> Steps<'a> {
    pub fn new(state_dir: &'a StateDir) -> Self {
        Steps { state_dir }
    }

    pub fn shown(&self) -> Value {
        let mut round: Value = store::open(&self.state_dir.db())
            .ok()
            .and_then(|conn| keep::Keep::on(&conn).serve_get(KEY).ok().flatten())
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_else(|| json!({}));
        let now = clock::now();
        settle(&mut round, now);
        if round["last"].is_object() {
            settle(&mut round["last"], now);
        }
        round
    }

    pub(crate) fn running(&self) -> Option<String> {
        self.shown()["steps"]
            .as_array()?
            .iter()
            .find(|one| one["state"] == "running")
            .and_then(|one| one["name"].as_str())
            .map(String::from)
    }

    fn save(&self, round: &Value) {
        if let Ok(conn) = store::open(&self.state_dir.db()) {
            keep::Keep::on(&conn)
                .serve_put(KEY, &round.to_string())
                .or_log("check round");
        }
    }

    fn row_began(&self, last: &Value, at: i64) -> i64 {
        let time = |field: &str| last[field].as_str().and_then(clock::parse);
        let started = time("startedAt");
        let Some(seen) = time("endedAt").or(started) else {
            return at;
        };
        let timing = Timing::read(self.state_dir);
        if timing.checks_stopped_after(seen, at).is_some() {
            return at;
        }
        time(ROW).or(started).unwrap_or(at)
    }

    pub(crate) fn begin(&self, at: i64) {
        let mut old = self.shown();
        let row_began = self.row_began(&old, at);
        if let Some(round) = old.as_object_mut() {
            round.remove("last");
            if round.get("endedAt").is_some_and(Value::is_null) {
                for one in round["steps"].as_array_mut().into_iter().flatten() {
                    if one["state"] == "running" {
                        one["state"] = json!("failed");
                        one["summary"] = json!("stopped before it ended");
                    }
                }
            }
        }
        let steps: Vec<Value> = ORDER
            .iter()
            .enumerate()
            .map(|(at_step, (key, name))| {
                let state = if at_step == 0 { "running" } else { "waiting" };
                step(key, name, state, 0.0, "", &[])
            })
            .collect();
        let mut round = json!({
            "startedAt": clock::stamp(at), "endedAt": null, "prs": [], "steps": steps,
            ROW: clock::stamp(row_began),
        });
        round["steps"][0]["startedAt"] = json!(clock::stamp_ms(clock::wall_ms()));
        if old["startedAt"].is_string() {
            round["last"] = old;
        }
        self.save(&round);
    }

    fn advance(
        round: &mut Value,
        current: &str,
        state: &str,
        summary: &str,
        lines: &[Value],
        more: &Value,
        next: Option<&str>,
    ) {
        let now = clock::wall_ms();
        for one in round["steps"].as_array_mut().into_iter().flatten() {
            if one["key"] == current {
                let from = one["startedAt"]
                    .as_str()
                    .and_then(clock::parse_ms)
                    .unwrap_or(now);
                one["state"] = json!(state);
                one["seconds"] = json!(took(from, now));
                one["summary"] = json!(summary);
                one["lines"] = Value::Array(lines.to_vec());
                for (key, value) in more.as_object().into_iter().flatten() {
                    one[key] = value.clone();
                }
            } else if Some(one["key"].as_str().unwrap_or("")) == next && one["state"] == "waiting" {
                one["state"] = json!("running");
                one["startedAt"] = json!(clock::stamp_ms(now));
            }
        }
    }

    pub(crate) fn progressed(&self, progress: Progress) {
        let mut round = self.shown();
        if round["steps"].is_null() {
            return;
        }
        match progress {
            Progress::JiraStarted => {
                let now = clock::wall_ms();
                for one in round["steps"].as_array_mut().into_iter().flatten() {
                    if one["key"] == "jira" && one["state"] == "waiting" {
                        one["state"] = json!("running");
                        one["startedAt"] = json!(clock::stamp_ms(now));
                    }
                }
            }
            Progress::Read { repos } => {
                let (summary, lines, more) = Reads(repos).of();
                let state = if repos.iter().any(|repo| repo.error.is_some()) {
                    "failed"
                } else {
                    "done"
                };
                Self::advance(
                    &mut round,
                    "github",
                    state,
                    &summary,
                    &lines,
                    &more,
                    Some("act"),
                );
            }
            Progress::Act { lines } => {
                let summary = acted(&lines);
                let lines: Vec<Value> = lines
                    .iter()
                    .map(|(text, amber)| line(text, *amber))
                    .collect();
                Self::advance(
                    &mut round,
                    "act",
                    "done",
                    &summary,
                    &lines,
                    &json!({}),
                    Some("jira"),
                );
            }
        }
        self.save(&round);
    }

    pub(crate) fn finish(&self, report: &Report, events: &[Event], ended: i64) -> String {
        let mut round = self.shown();
        let jira = &report.jira;
        let lines: Vec<Value> = jira
            .lines
            .iter()
            .map(|(text, amber)| line(text, *amber))
            .collect();
        Self::advance(
            &mut round,
            "jira",
            jira.state,
            &jira.summary,
            &lines,
            &json!({}),
            Some("slack"),
        );
        let slack = &report.slack;
        let slack_lines: Vec<Value> = slack
            .lines
            .iter()
            .map(|(text, amber)| line(text, *amber))
            .collect();
        Self::advance(
            &mut round,
            "slack",
            slack.state,
            &slack.summary,
            &slack_lines,
            &json!({}),
            None,
        );
        for one in round["steps"].as_array_mut().into_iter().flatten() {
            if one["key"] == "jira" {
                one["seconds"] = json!((jira.seconds * 10.0).round() / 10.0);
            } else if one["key"] == "slack" {
                one["seconds"] = json!((slack.seconds * 10.0).round() / 10.0);
            }
        }
        round["prs"] = Changes::of(report, events);
        round["endedAt"] = json!(clock::stamp(ended));
        let line = told(&round, report.summary().trim_end(), clock::wall_ms());
        self.save(&round);
        line
    }

    pub(crate) fn failed(&self, why: &str, ended: i64) {
        self.finish_as("failed", why, ended, false);
    }

    pub(crate) fn paused(&self, why: &str, ended: i64) {
        self.finish_as("skipped", why, ended, true);
    }

    fn finish_as(&self, state: &str, why: &str, ended: i64, clear_failed: bool) {
        let mut round = self.shown();
        if !round.get("endedAt").is_some_and(Value::is_null) {
            return;
        }
        for one in round["steps"].as_array_mut().into_iter().flatten() {
            let running = one["state"] == "running";
            if running || (clear_failed && one["state"] == "failed") {
                if running {
                    let now = clock::wall_ms();
                    let from = one["startedAt"]
                        .as_str()
                        .and_then(clock::parse_ms)
                        .unwrap_or(now);
                    one["seconds"] = json!(took(from, now));
                }
                one["state"] = json!(state);
                one["summary"] = json!(why);
            }
        }
        round["endedAt"] = json!(clock::stamp(ended));
        self.save(&round);
    }
}

#[cfg(test)]
#[path = "tests/steps.rs"]
mod tests;
