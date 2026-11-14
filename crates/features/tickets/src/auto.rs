//! Plan by itself and Build by itself (Settings › Tickets), after each check and only inside the working hours.
//! Plan starts the To Do tickets of an active sprint that are yours, nobody holds and no open link to a ticket outside
//! its story ("is blocked by" or "depends on") stops, in Jira's rank, while fewer than Sessions at once plan or build; a subtask whose sibling is not done waits
//! for it. An In Progress ticket of yours is started too when nothing is on it: no PR, no session, and no branch on
//! origin that names its key (you may work on it by hand). A ticket with a PR in any state is left alone, quietly. A story with subtasks is never started, its subtasks are. Build builds each plan that is ready, as if you
//! pressed Build it. A start that cannot launch holds Plan to the next check. The two grey texts of a ticket that waits
//! for PR Watch ("Queued · 1st", "Builds by itself · waiting since 20:31") are here too.
use prw_core::config::Settings;
use std::collections::HashMap;

use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::table::{Registry, Who};
use prw_core::{clock, log};
use serde_json::{json, Value};

use crate::branches::Branches;
use crate::event::StepEvent;
use crate::order::Needs;
use crate::ticket::Ticket;
use crate::who::OnTicket;
use crate::{button, claims, prs, read};

/// The steps whose session plans or builds: they count against Sessions at once.
const BUSY: [&str; 5] = ["read", "plan", "plan_ready", "build", "test"];
const DEFAULT_AT_ONCE: u64 = 1;

/// Plan by itself and Build by itself in `state_dir`.
pub struct Auto<'a> {
    pub state_dir: &'a StateDir,
}

/// 1 → "1st", 2 → "2nd", 11 → "11th", 22 → "22nd".
pub(crate) fn ordinal(n: usize) -> String {
    let end = match (n % 100, n % 10) {
        (11..=13, _) => "th",
        (_, 1) => "st",
        (_, 2) => "nd",
        (_, 3) => "rd",
        _ => "th",
    };
    format!("{n}{end}")
}

/// The row's words for the ticket at `place` (from 1) in the line Plan by itself starts from; `most`: Sessions at once.
pub(crate) fn queued(place: usize, most: usize) -> Value {
    json!({"kind": "queued", "tone": "", "text": format!("Queued · {}", ordinal(place)),
        "title": format!("PR Watch plans it when a session is free (Sessions at once: {most})")})
}

/// The step's words for a plan that was ready at `since` (seconds) while Build by itself is on, in local time.
pub(crate) fn builds_by_itself(since: i64) -> String {
    let minutes = clock::local_minutes(since);
    format!(
        "Builds by itself · waiting since {:02}:{:02}",
        minutes / 60,
        minutes % 60
    )
}

/// {ticket: its parent}, for the rows that have one.
fn parents<'a>(rows: &[&'a Value]) -> HashMap<&'a str, &'a str> {
    rows.iter()
        .filter_map(|row| Some((row["key"].as_str()?, row["parent"]["key"].as_str()?)))
        .collect()
}

/// True when an open link of `row` names a ticket outside its story. A subtask's link to a sibling does not count:
/// the subtask is planned and waits for the sibling's turn (`Needs::blocker`).
fn blocked_outside(row: &Value, parents: &HashMap<&str, &str>) -> bool {
    let story = row["parent"]["key"]
        .as_str()
        .filter(|_| row["subtask"] == true);
    row["blockedBy"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|one| {
            let sibling = one.as_str().and_then(|key| parents.get(key)).copied();
            story.is_none() || sibling != story
        })
}

/// A To Do or In Progress ticket of an active sprint, yours, that no open link to a ticket outside its story blocks
/// and that heads no subtasks.
fn plannable(row: &Value, parents: &HashMap<&str, &str>) -> bool {
    row["mine"] == true
        && (row["category"] == read::TODO || row["category"] == read::PROGRESS)
        && row["sprint"]["state"] == "active"
        && !blocked_outside(row, parents)
        && !row["key"]
            .as_str()
            .is_some_and(|key| parents.values().any(|head| *head == key))
}

impl Auto<'_> {
    /// True when nothing has started on `key` yet: no step, no claim, no PR in any state.
    fn fresh(conn: &Connection, steps: &HashMap<String, Ticket>, key: &str) -> bool {
        !steps.contains_key(key) && claims::held(conn, key).is_none() && !prs::has_any(conn, key)
    }

    pub(crate) fn switch(&self, name: &str) -> bool {
        Settings::of(self.state_dir).setting("tickets")[name] == true
    }

    pub(crate) fn working(&self, now: i64) -> bool {
        Settings::of(self.state_dir).working_at(now)
    }

    /// Sessions at once, as Plan counts them.
    pub fn most(&self) -> usize {
        Settings::of(self.state_dir).setting("tickets")["at_once"]
            .as_u64()
            .unwrap_or(DEFAULT_AT_ONCE)
            .clamp(1, 4) as usize
    }

    /// True when nothing is on the In Progress ticket: no PR of yours, no open PR of a teammate's that names it, no session
    /// of PR Watch's, no branch on origin that names its key. A branch that cannot be looked up is not nothing.
    fn idle(&self, conn: &Connection, key: &str) -> bool {
        !prs::has_any(conn, key)
            && OnTicket { conn, key }.teammate_pr().is_none()
            && button::no_session(conn, key)
            && Branches {
                state_dir: self.state_dir,
            }
            .naming(key)
            .is_ok_and(|found| found.is_empty())
    }

    /// The keys of the tickets Plan by itself starts next, in the order it takes them, while its switch is on and the last
    /// read of Jira worked. The row of each says "Queued · 1st" and on. An In Progress ticket counts when no kept branch,
    /// PR or session of PR Watch's is on it (the look at origin itself waits for the start).
    pub fn queue(&self, conn: &Connection, data: &Value) -> Vec<String> {
        if !self.switch("auto_plan") || !data["failedAt"].is_null() {
            return Vec::new();
        }
        let rows = read::all(data);
        let steps = Ticket::with_steps(conn, &rows);
        let needs = Needs::of(conn, &rows);
        let parents = parents(&rows);
        rows.iter()
            .filter(|row| plannable(row, &parents))
            .filter_map(|row| row["key"].as_str().map(|key| (row, key)))
            .filter(|(row, key)| {
                Self::fresh(conn, &steps, key)
                    && needs.blocker(&rows, &steps, key).is_none()
                    && (row["category"] != read::PROGRESS || button::nobody(conn, key, false))
            })
            .map(|(_, key)| key.to_string())
            .collect()
    }

    fn plan(&self, reg: &Registry, conn: &mut Connection, data: &Value, now: i64) -> Vec<String> {
        let rows = read::all(data);
        let steps = Ticket::with_steps(conn, &rows);
        let needs = Needs::of(conn, &rows);
        let parents = parents(&rows);
        let busy = steps
            .values()
            .filter(|ticket| BUSY.contains(&ticket.id()))
            .count();
        let mut room = self.most().saturating_sub(busy);
        let mut lines = Vec::new();
        for row in rows.iter().filter(|row| plannable(row, &parents)) {
            let key = row["key"].as_str().unwrap_or("");
            if !Self::fresh(conn, &steps, key) {
                continue;
            }
            let started_by_hand = row["category"] == read::PROGRESS;
            if needs.blocker(&rows, &steps, key).is_some() {
                if !started_by_hand {
                    lines.extend(Ticket::of(conn, key).wait((conn, reg), now));
                }
            } else if room > 0 && (!started_by_hand || self.idle(conn, key)) {
                match Ticket::of(conn, key).start_by(
                    self.state_dir,
                    reg,
                    conn,
                    &Value::Null,
                    Who::App,
                    now,
                ) {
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

    fn build(&self, reg: &Registry, conn: &mut Connection, data: &Value, now: i64) -> Vec<String> {
        let mut lines = Vec::new();
        let mut ready: Vec<Ticket> = Ticket::with_steps(conn, &read::all(data))
            .into_values()
            .filter(|ticket| ticket.id() == "plan_ready")
            .collect();
        ready.sort_by(|one, other| one.key().cmp(other.key()));
        for ticket in ready {
            let key = ticket.key();
            if claims::held(conn, key).is_some() {
                continue;
            }
            let built = ticket
                .advance(
                    (conn, reg),
                    (StepEvent::BuildIt, "Build by itself"),
                    Who::App,
                    now,
                )
                .and_then(|_| Ticket::of(conn, key).build_session(self.state_dir, conn));
            lines.push(match built {
                Ok(said) => format!("{key}: Build by itself: {said}"),
                Err(why) => format!("{key}: Build by itself did not build it: {why}"),
            });
        }
        lines
    }

    /// The check's turn: Plan's, then Build's, each only when its switch is on and the hours allow.
    pub fn follow(
        &self,
        reg: &Registry,
        conn: &mut Connection,
        data: &Value,
        now: i64,
    ) -> Vec<String> {
        if !self.working(now) {
            return Vec::new();
        }
        let mut lines = Vec::new();
        if self.switch("auto_plan") {
            lines.extend(self.plan(reg, conn, data, now));
        }
        if self.switch("auto_build") {
            lines.extend(self.build(reg, conn, data, now));
        }
        for line in &lines {
            log::action(&format!("tickets: {line}"));
        }
        lines
    }
}

#[cfg(test)]
#[path = "tests/auto.rs"]
mod tests;
