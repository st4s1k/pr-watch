//! The check's four steps, kept whole in pr-watch.db as the check goes: the order it runs them in, each with its state,
//! seconds, summary and lines, the check before as `last`, and each PR's line of what changed. The header's status
//! opens them (DECISIONS "The header's status opens the check's steps").
use std::path::Path;

use prw_check::Report;
use prw_core::{clock, keep, paths, store};
use serde_json::{json, Value};

use crate::events::Event;

const KEY: &str = "check-steps";
const ORDER: [(&str, &str); 4] = [
    ("github", "Read GitHub"),
    ("cards", "Write the cards"),
    ("act", "Act on each PR"),
    ("jira", "Read Jira"),
];

/// The steps of this check and the check before, `{}` before the first check.
pub fn shown(state_dir: &Path) -> Value {
    store::open(&paths::db(state_dir))
        .ok()
        .and_then(|conn| keep::serve_get(&conn, KEY).ok().flatten())
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_else(|| json!({}))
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

fn line(text: &str, amber: bool) -> Value {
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
    if old["startedAt"].is_string() {
        round["last"] = old;
    }
    save(state_dir, &round);
}

/// The check read and settled; the steps end.
pub fn finish(state_dir: &Path, report: &Report, events: &[Event], ended: i64) {
    let mut round = shown(state_dir);
    let acted: Vec<Value> = report
        .prs
        .iter()
        .filter(|(answer, _)| answer.moved || answer.parked || answer.start.is_some())
        .map(|(answer, _)| {
            line(
                &format!("{}: {}", answer.key.replacen('#', " #", 1), answer.state),
                answer.parked,
            )
        })
        .collect();
    round["steps"] = json!([
        step(
            "github",
            ORDER[0].1,
            if report.failed.is_empty() {
                "done"
            } else {
                "failed"
            },
            report.read_secs,
            &format!("{} repos, {} PRs", report.repos, report.found.len()),
            report
                .failed
                .iter()
                .map(|(_, why)| line(why, true))
                .collect()
        ),
        step(
            "cards",
            ORDER[1].1,
            "done",
            report.write_secs,
            &format!("{} cards", report.found.len()),
            Vec::new()
        ),
        step(
            "act",
            ORDER[2].1,
            "done",
            0.0,
            &if acted.is_empty() {
                "nothing to do".to_string()
            } else {
                format!("{} PRs moved", acted.len())
            },
            acted
        ),
        step(
            "jira",
            ORDER[3].1,
            report.jira.state,
            report.jira.seconds,
            &report.jira.summary,
            report
                .jira
                .lines
                .iter()
                .map(|(text, amber)| line(text, *amber))
                .collect()
        ),
    ]);
    round["prs"] = Value::Array(
        report
            .found
            .iter()
            .map(|picture| {
                let (repo, number) = picture.key.split_once('#').unwrap_or((&picture.key, ""));
                let told: Vec<Value> = events
                    .iter()
                    .filter(|event| event.key == picture.key)
                    .map(|event| {
                        line(
                            event
                                .text
                                .split_once(": ")
                                .map_or(&event.text, |(_, said)| said),
                            false,
                        )
                    })
                    .collect();
                let said = if !report.before.contains_key(&picture.key) {
                    vec![line("first look", false)]
                } else if told.is_empty() {
                    vec![line("no change", false)]
                } else {
                    told
                };
                json!({"repo": repo, "number": number.parse::<u64>().unwrap_or(0), "said": said})
            })
            .collect(),
    );
    round["endedAt"] = json!(clock::stamp(ended));
    save(state_dir, &round);
}

/// The check could not run or end: the running step failed with `why`.
pub fn failed(state_dir: &Path, why: &str, ended: i64) {
    let mut round = shown(state_dir);
    for one in round["steps"].as_array_mut().into_iter().flatten() {
        if one["state"] == "running" {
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
    fn a_check_runs_from_its_start_to_its_end_or_a_quarter_hour() {
        let began = clock::parse("2026-10-30T08:00:00Z").unwrap();
        let round = |ended: Value| json!({"startedAt": clock::stamp(began), "endedAt": ended});
        assert!(on(&round(Value::Null), began + 60));
        assert!(!on(&round(json!(clock::stamp(began + 30))), began + 60));
        assert!(!on(&round(Value::Null), began + SINCE));
        assert!(!on(&json!({}), began));
    }
}
