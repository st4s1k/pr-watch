//! The check's four steps, kept whole in pr-watch.db as the check goes: the order it runs them in, each with its state,
//! seconds, summary and lines, the check before as `last`, and each PR's line of what changed. The header's status
//! opens them (DECISIONS "The header's status opens the check's steps").

use prw_core::power::CHECK as KEY;
use prw_core::statedir::StateDir;
use prw_core::{clock, keep, store};
use prw_pr::check::{Progress, Report};
use serde_json::{json, Value};

use crate::changes::Changes;
use crate::events::Event;
use crate::reads::Reads;

const ORDER: [(&str, &str); 4] = [
    ("github", "Read GitHub"),
    ("cards", "Write the cards"),
    ("act", "Act on each PR"),
    ("jira", "Read Jira"),
];

/// A Jira row still running this long after the check's end: its read was not due, so it kept the last one.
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

fn step(
    key: &str,
    name: &str,
    state: &str,
    seconds: f64,
    summary: &str,
    lines: Vec<Value>,
) -> Value {
    json!({"key": key, "name": name, "state": state, "seconds": seconds, "summary": summary, "lines": lines})
}

/// Seconds between two wall-clock stamps (milliseconds), to one decimal and never more than it was: the steps of a check
/// then add up to no more than the check took.
pub fn took(from: i64, to: i64) -> f64 {
    ((to - from).max(0) / 100) as f64 / 10.0
}

/// The steps of the check in one state folder.
pub struct Steps<'a> {
    state_dir: &'a StateDir,
}

impl<'a> Steps<'a> {
    pub fn new(state_dir: &'a StateDir) -> Self {
        Steps { state_dir }
    }

    /// The steps of this check and the check before, `{}` before the first check.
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

    fn save(&self, round: &Value) {
        if let Ok(conn) = store::open(&self.state_dir.db()) {
            let _ = keep::Keep::on(&conn).serve_put(KEY, &round.to_string());
        }
    }

    /// A check starts: GitHub runs, the others wait; the check before is kept as `last`.
    pub(crate) fn begin(&self, at: i64) {
        let mut old = self.shown();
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
                step(key, name, state, 0.0, "", Vec::new())
            })
            .collect();
        let mut round =
            json!({"startedAt": clock::stamp(at), "endedAt": null, "prs": [], "steps": steps});
        round["steps"][0]["startedAt"] = json!(clock::stamp_ms(clock::wall_ms()));
        if old["startedAt"].is_string() {
            round["last"] = old;
        }
        self.save(&round);
    }

    /// The running step ends (`state`, its seconds, `summary`, `lines`, and what `more` adds) and `next`, if any, starts, in
    /// the same instant.
    fn advance(
        round: &mut Value,
        state: &str,
        summary: &str,
        lines: Vec<Value>,
        more: Value,
        next: Option<&str>,
    ) {
        let now = clock::wall_ms();
        for one in round["steps"].as_array_mut().into_iter().flatten() {
            if one["state"] == "running" {
                let from = one["startedAt"]
                    .as_str()
                    .and_then(clock::parse_ms)
                    .unwrap_or(now);
                one["state"] = json!(state);
                one["seconds"] = json!(took(from, now));
                one["summary"] = json!(summary);
                one["lines"] = Value::Array(lines.clone());
                for (key, value) in more.as_object().into_iter().flatten() {
                    one[key] = value.clone();
                }
            } else if Some(one["key"].as_str().unwrap_or("")) == next {
                one["state"] = json!("running");
                one["startedAt"] = json!(clock::stamp_ms(now));
            }
        }
    }

    /// A step of the running check ended: it takes its seconds now, the next one starts.
    pub(crate) fn progressed(&self, progress: Progress) {
        let mut round = self.shown();
        if round["steps"].is_null() {
            return;
        }
        match progress {
            Progress::Read { repos } => {
                let (summary, lines, more) = Reads(repos).of();
                let state = if repos.iter().any(|repo| repo.error.is_some()) {
                    "failed"
                } else {
                    "done"
                };
                Self::advance(&mut round, state, &summary, lines, more, Some("cards"));
            }
            Progress::Cards { cards } => {
                Self::advance(
                    &mut round,
                    "done",
                    &format!("{cards} cards"),
                    Vec::new(),
                    json!({}),
                    Some("act"),
                );
            }
            Progress::Act { lines } => {
                let did = lines
                    .iter()
                    .filter(|(text, _)| {
                        !text.ends_with("nothing new") && !text.ends_with("nothing to move")
                    })
                    .count();
                let summary = if did == 0 {
                    "nothing to do".to_string()
                } else {
                    format!("{did} done")
                };
                let lines = lines
                    .iter()
                    .map(|(text, amber)| line(text, *amber))
                    .collect();
                Self::advance(&mut round, "done", &summary, lines, json!({}), Some("jira"));
            }
        }
        self.save(&round);
    }

    /// The check read and settled; the Jira step and the check end.
    pub(crate) fn finish(&self, report: &Report, events: &[Event], ended: i64) {
        let mut round = self.shown();
        let jira = &report.jira;
        let lines = jira
            .lines
            .iter()
            .map(|(text, amber)| line(text, *amber))
            .collect();
        Self::advance(
            &mut round,
            jira.state,
            &jira.summary,
            lines,
            json!({}),
            None,
        );
        round["prs"] = Changes::of(report, events);
        round["endedAt"] = json!(clock::stamp(ended));
        self.save(&round);
    }

    /// The check could not run or end: the running step failed with `why`.
    pub(crate) fn failed(&self, why: &str, ended: i64) {
        let mut round = self.shown();
        for one in round["steps"].as_array_mut().into_iter().flatten() {
            if one["state"] == "running" {
                let now = clock::wall_ms();
                let from = one["startedAt"]
                    .as_str()
                    .and_then(clock::parse_ms)
                    .unwrap_or(now);
                one["seconds"] = json!(took(from, now));
                one["state"] = json!("failed");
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
