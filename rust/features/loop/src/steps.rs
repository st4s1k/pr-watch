//! The check's four steps, kept whole in pr-watch.db as the check goes: the order it runs them in, each with its state,
//! seconds, summary and lines, the check before as `last`, and each PR's line of what changed. The header's status
//! opens them (DECISIONS "The header's status opens the check's steps").
use std::path::Path;

use prw_check::{Progress, Report};
use prw_core::{clock, keep, paths, store};
use serde_json::{json, Value};

use crate::events::Event;
use crate::{changes, reads};

const KEY: &str = "check-steps";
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

/// The steps of this check and the check before, `{}` before the first check.
pub fn shown(state_dir: &Path) -> Value {
    let mut round: Value = store::open(&paths::db(state_dir))
        .ok()
        .and_then(|conn| keep::serve_get(&conn, KEY).ok().flatten())
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_else(|| json!({}));
    let now = clock::now();
    settle(&mut round, now);
    if round["last"].is_object() {
        settle(&mut round["last"], now);
    }
    round
}

/// A check that began and did not end, and began less than `SINCE` ago (one that died is not running for ever).
pub fn running(state_dir: &Path, now: i64) -> bool {
    on(&shown(state_dir), now)
}

const SINCE: i64 = 15 * 60;

fn on(round: &Value, now: i64) -> bool {
    round["endedAt"].is_null()
        && round["startedAt"]
            .as_str()
            .and_then(clock::parse)
            .is_some_and(|began| (0..SINCE).contains(&(now - began)))
}

fn save(state_dir: &Path, round: &Value) {
    if let Ok(mut conn) = store::open(&paths::db(state_dir)) {
        let _ = keep::serve_put(&mut conn, KEY, &round.to_string());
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

/// A check starts: GitHub runs, the others wait; the check before is kept as `last`.
pub fn begin(state_dir: &Path, at: i64) {
    let mut old = shown(state_dir);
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
    save(state_dir, &round);
}

/// The running step ends (`state`, its seconds, `summary`, `lines`, and what `more` adds) and `next`, if any, starts, in
/// the same instant.
fn advance(round: &mut Value, ended: (&str, &str, Vec<Value>, Value), next: Option<&str>) {
    let (state, summary, lines, more) = ended;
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
pub fn progressed(state_dir: &Path, progress: Progress) {
    let mut round = shown(state_dir);
    if round["steps"].is_null() {
        return;
    }
    match progress {
        Progress::Read { repos } => {
            let (summary, lines, more) = reads::of(repos);
            let state = if repos.iter().any(|repo| repo.error.is_some()) {
                "failed"
            } else {
                "done"
            };
            advance(&mut round, (state, &summary, lines, more), Some("cards"));
        }
        Progress::Cards { cards } => {
            advance(
                &mut round,
                ("done", &format!("{cards} cards"), Vec::new(), json!({})),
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
            advance(
                &mut round,
                ("done", &summary, lines, json!({})),
                Some("jira"),
            );
        }
    }
    save(state_dir, &round);
}

/// The check read and settled; the Jira step and the check end.
pub fn finish(state_dir: &Path, report: &Report, events: &[Event], ended: i64) {
    let mut round = shown(state_dir);
    let jira = &report.jira;
    let lines = jira
        .lines
        .iter()
        .map(|(text, amber)| line(text, *amber))
        .collect();
    advance(
        &mut round,
        (jira.state, &jira.summary, lines, json!({})),
        None,
    );
    round["prs"] = changes::of(report, events);
    round["endedAt"] = json!(clock::stamp(ended));
    save(state_dir, &round);
}

/// The check could not run or end: the running step failed with `why`.
pub fn failed(state_dir: &Path, why: &str, ended: i64) {
    let mut round = shown(state_dir);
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
    save(state_dir, &round);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_jira_row_still_running_two_minutes_after_the_check_kept_the_last_read() {
        let row = |ended: &str| json!({"endedAt": ended, "steps": [{"key": "jira", "state": "running", "summary": ""}]});
        let began = clock::parse("2026-10-30T08:00:00Z").unwrap();
        let (mut soon, mut late) = (row("2026-10-30T08:00:00Z"), row("2026-10-30T08:00:00Z"));
        settle(&mut soon, began + JIRA_WAIT - 1);
        settle(&mut late, began + JIRA_WAIT);
        assert_eq!(soon["steps"][0]["state"], "running");
        assert_eq!(late["steps"][0]["state"], "skipped");
        assert_eq!(late["steps"][0]["summary"], "kept the last read");
    }

    #[test]
    fn the_seconds_of_steps_that_follow_each_other_add_up_to_no_more_than_the_whole() {
        let stops = [1_000, 1_190, 2_450, 2_460, 7_999];
        let parts: f64 = stops.windows(2).map(|pair| took(pair[0], pair[1])).sum();
        assert!(parts <= took(stops[0], stops[4]) + 1e-9, "{parts}");
        assert_eq!(took(0, 3_290), 3.2);
    }

    #[test]
    fn a_check_runs_from_its_start_to_its_end_or_a_quarter_hour() {
        let began = clock::parse("2026-10-30T08:00:00Z").unwrap();
        let round = |ended: Value| json!({"startedAt": clock::stamp(began), "endedAt": ended});
        assert!(on(&round(Value::Null), began + 60));
        assert!(!on(&round(json!(clock::stamp(began + 30))), began + 60));
        assert!(!on(&round(Value::Null), began + SINCE));
        assert!(!on(&json!({}), began));
    }
}
