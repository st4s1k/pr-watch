//! Plan by itself and Build by itself (Settings › Tickets), after each check and only inside the working hours.
//! Plan starts the To Do tickets of an active sprint that are yours, nobody holds and no open "is blocked by" link
//! stops, in Jira's rank, while fewer than Sessions at once plan or build; a subtask whose sibling is not done waits
//! for it. An In Progress ticket of yours is started too when nothing is on it: no PR, no session, and no branch on
//! origin that names its key (you may work on it by hand). A ticket with a PR in any state is left alone, quietly. A story with subtasks is never started, its subtasks are. Build builds each plan that is ready, as if you
//! pressed Build it. A start that cannot launch holds Plan to the next check.
use std::collections::{HashMap, HashSet};
use std::path::Path;

use prw_core::door::{self, Call};
use prw_core::store::Connection;
use prw_core::table::Registry;
use prw_core::{clock, log, settings};
use serde_json::Value;

use crate::event::StepEvent;
use crate::flow::{move_step, steps_of, TABLE};
use crate::{branches, button, claims, order, prs, read, who, work};

/// The steps whose session plans or builds: they count against Sessions at once.
const BUSY: [&str; 5] = ["read", "plan", "plan_ready", "build", "test"];
const DEFAULT_AT_ONCE: u64 = 1;

pub(crate) fn switch(state_dir: &Path, name: &str) -> bool {
    settings::setting(state_dir, "tickets")[name] == true
}

pub(crate) fn working(state_dir: &Path, now: i64) -> bool {
    settings::within(
        settings::working_hours(state_dir),
        clock::local_minutes(now),
    )
}

fn at_once(state_dir: &Path) -> usize {
    settings::setting(state_dir, "tickets")["at_once"]
        .as_u64()
        .unwrap_or(DEFAULT_AT_ONCE)
        .clamp(1, 4) as usize
}

/// A To Do or In Progress ticket of an active sprint, yours, that no open link blocks and that heads no subtasks.
fn plannable(row: &Value, heads: &HashSet<&str>) -> bool {
    row["mine"] == true
        && (row["category"] == read::TODO || row["category"] == read::PROGRESS)
        && row["sprint"]["state"] == "active"
        && row["blockedBy"].as_array().is_none_or(Vec::is_empty)
        && !row["key"].as_str().is_some_and(|key| heads.contains(key))
}

/// A subtask whose sibling is not done waits for it: the check starts its plan when the sibling ends.
fn wait(conn: &mut Connection, reg: &Registry, key: &str, now: i64) -> Option<String> {
    let call = Call {
        tbl: TABLE,
        key,
        event: StepEvent::Wait.as_str(),
        by: "app",
        version: None,
        why: Some("its sibling is not done"),
        job_kind: None,
    };
    door::move_key(conn, reg, &call, now)
        .ok()
        .map(|_| format!("{key}: waits for its sibling"))
}

/// True when nothing is on the In Progress ticket: no PR of yours, no open PR of a teammate's that names it, no session
/// of PR Watch's, no branch on origin that names its key. A branch that cannot be looked up is not nothing.
fn idle(state_dir: &Path, conn: &Connection, key: &str) -> bool {
    !prs::has_any(conn, key)
        && who::teammate_pr(conn, key).is_none()
        && button::no_session(conn, key)
        && branches::naming(state_dir, key).is_ok_and(|found| found.is_empty())
}

/// True when nothing has started on `key` yet: no step, no claim, no PR in any state.
fn fresh(conn: &Connection, steps: &HashMap<String, (String, i64)>, key: &str) -> bool {
    !steps.contains_key(key) && claims::held(conn, key).is_none() && !prs::has_any(conn, key)
}

/// The keys of the tickets Plan by itself starts next, in the order it takes them, while its switch is on and the last
/// read of Jira worked. The row of each says "Queued · 1st" and on. An In Progress ticket counts when no kept branch,
/// PR or session of PR Watch's is on it (the look at origin itself waits for the start).
pub fn queue(state_dir: &Path, conn: &Connection, data: &Value) -> Vec<String> {
    if !switch(state_dir, "auto_plan") || !data["failedAt"].is_null() {
        return Vec::new();
    }
    let rows = read::all(data);
    let steps = steps_of(conn, &rows);
    let needs = order::needs(conn, &rows);
    let heads: HashSet<&str> = rows
        .iter()
        .filter_map(|row| row["parent"]["key"].as_str())
        .collect();
    rows.iter()
        .filter(|row| plannable(row, &heads))
        .filter_map(|row| row["key"].as_str().map(|key| (row, key)))
        .filter(|(row, key)| {
            fresh(conn, &steps, key)
                && order::blocker(&rows, (&steps, &needs), key).is_none()
                && (row["category"] != read::PROGRESS || button::nobody(conn, key, false))
        })
        .map(|(_, key)| key.to_string())
        .collect()
}

/// Sessions at once, as Plan counts them.
pub fn most(state_dir: &Path) -> usize {
    at_once(state_dir)
}

fn plan(
    state_dir: &Path,
    reg: &Registry,
    conn: &mut Connection,
    data: &Value,
    now: i64,
) -> Vec<String> {
    let rows = read::all(data);
    let steps = steps_of(conn, &rows);
    let needs = order::needs(conn, &rows);
    let heads: HashSet<&str> = rows
        .iter()
        .filter_map(|row| row["parent"]["key"].as_str())
        .collect();
    let busy = steps
        .values()
        .filter(|(step, _)| BUSY.contains(&step.as_str()))
        .count();
    let mut room = at_once(state_dir).saturating_sub(busy);
    let mut lines = Vec::new();
    for row in rows.iter().filter(|row| plannable(row, &heads)) {
        let key = row["key"].as_str().unwrap_or("");
        if !fresh(conn, &steps, key) {
            continue;
        }
        let started_by_hand = row["category"] == read::PROGRESS;
        if order::blocker(&rows, (&steps, &needs), key).is_some() {
            if !started_by_hand {
                lines.extend(wait(conn, reg, key, now));
            }
        } else if room > 0 && (!started_by_hand || idle(state_dir, conn, key)) {
            match work::start_by(state_dir, reg, conn, (key, "app"), &Value::Null, now) {
                Ok(said) => {
                    room -= 1;
                    lines.push(format!("{key}: Plan by itself: {said}"));
                }
                Err(why) => {
                    lines.push(format!("{key}: Plan by itself did not start it: {why}"));
                    break;
                }
            }
        }
    }
    lines
}

fn build(
    state_dir: &Path,
    reg: &Registry,
    conn: &mut Connection,
    data: &Value,
    now: i64,
) -> Vec<String> {
    let mut lines = Vec::new();
    let mut ready: Vec<String> = steps_of(conn, &read::all(data))
        .into_iter()
        .filter(|(_, (step, _))| step == "plan_ready")
        .map(|(key, _)| key)
        .collect();
    ready.sort();
    for key in ready {
        if claims::held(conn, &key).is_some() {
            continue;
        }
        let built = move_step(
            conn,
            reg,
            (&key, StepEvent::BuildIt, "Build by itself"),
            "app",
            now,
        )
        .and_then(|_| work::build_session(state_dir, conn, &key));
        lines.push(match built {
            Ok(said) => format!("{key}: Build by itself: {said}"),
            Err(why) => format!("{key}: Build by itself did not build it: {why}"),
        });
    }
    lines
}

/// The check's turn: Plan's, then Build's, each only when its switch is on and the hours allow.
pub fn follow(
    state_dir: &Path,
    reg: &Registry,
    conn: &mut Connection,
    data: &Value,
    now: i64,
) -> Vec<String> {
    if !working(state_dir, now) {
        return Vec::new();
    }
    let mut lines = Vec::new();
    if switch(state_dir, "auto_plan") {
        lines.extend(plan(state_dir, reg, conn, data, now));
    }
    if switch(state_dir, "auto_build") {
        lines.extend(build(state_dir, reg, conn, data, now));
    }
    for line in &lines {
        log::action(&format!("tickets: {line}"));
    }
    lines
}
