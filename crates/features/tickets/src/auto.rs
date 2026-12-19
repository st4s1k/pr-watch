use prw_core::config::Settings;
use prw_core::githost::GitHost;
use std::collections::HashMap;
use std::sync::Arc;

use prw_core::log::{self, OrLog};
use prw_core::table::Who;
use prw_store::keep;
use prw_store::registry::Registry;
use prw_store::store::Db;
use prw_types::clock;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::branches::Branches;
use crate::buildstart::BuildStart;
use crate::button::Button;
use crate::children::Children;
use crate::decision::Action;
use crate::order::Needs;
use crate::rules::auto::{NeedsIdle, Planned, Ready, FAILED_START_NOTE};
use crate::ticket::Ticket;
use crate::ticketclaims::TicketClaims;
use crate::ticketrun::TicketRun;
use crate::who::OnTicket;
use crate::{prs::TicketPrs, read};

const BUSY: [&str; 5] = ["read", "plan", "plan_ready", "build", "test"];
const DEFAULT_AT_ONCE: u64 = 1;
const REFUSED: &str = "plan-refused";

pub struct Auto<'a> {
    pub state_dir: &'a StateDir,
}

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

pub(crate) fn queued(place: usize, most: usize) -> Value {
    json!({"kind": "queued", "tone": "", "text": format!("Queued · {}", ordinal(place)),
        "title": format!("PR Watch plans it when a session is free (Sessions at once: {most})")})
}

pub(crate) fn refused(why: &str) -> Value {
    json!({"kind": "waits", "tone": "", "text": format!("Plan by itself could not start it: {why}"),
        "title": "PR Watch tries again at the next check"})
}

pub(crate) fn builds_by_itself(since: i64) -> String {
    let minutes = clock::local_minutes(since);
    format!(
        "Builds by itself · waiting since {:02}:{:02}",
        minutes / 60,
        minutes % 60
    )
}

fn parents<'a>(rows: &[&'a Value]) -> HashMap<&'a str, &'a str> {
    rows.iter()
        .filter_map(|row| Some((row["key"].as_str()?, row["parent"]["key"].as_str()?)))
        .collect()
}

fn blocked_outside(row: &Value, parents: &HashMap<&str, &str>) -> bool {
    let story = prw_store::claimed::story_in(row);
    read::blockers(row).any(|key| story.is_none() || parents.get(key).copied() != story)
}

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
    fn fresh(
        claims: &TicketClaims,
        prs: &TicketPrs,
        steps: &HashMap<String, Ticket>,
        key: &str,
    ) -> bool {
        !steps.contains_key(key) && !claims.held(key) && !prs.has_any(key)
    }

    pub(crate) fn switch(&self, name: &str) -> bool {
        Settings::of(self.state_dir).setting("tickets")[name] == true
    }

    pub(crate) fn working(&self, now: i64) -> bool {
        Settings::of(self.state_dir).working_at(now)
    }

    pub fn most(&self) -> usize {
        Settings::of(self.state_dir).setting("tickets")["at_once"]
            .as_u64()
            .unwrap_or(DEFAULT_AT_ONCE)
            .clamp(1, 4) as usize
    }

    fn idle(&self, conn: &Db, prs: &TicketPrs, branches: Option<&dyn GitHost>, key: &str) -> bool {
        !prs.has_any(key)
            && OnTicket { prs, key }.teammate_pr().is_none()
            && Button { conn, key }.no_session()
            && Branches {
                state_dir: self.state_dir,
                branches,
            }
            .naming(key)
            .is_ok_and(|found| found.is_empty())
    }

    pub(crate) fn refusals(&self, conn: &Db) -> HashMap<String, String> {
        if !self.switch("auto_plan") {
            return HashMap::new();
        }
        keep::Keep::on(conn)
            .notes(REFUSED)
            .unwrap_or_default()
            .into_iter()
            .collect()
    }

    pub fn queue(&self, conn: &Db, prs: &TicketPrs, data: &Value) -> Vec<String> {
        if !self.switch("auto_plan") || !data["failedAt"].is_null() {
            return Vec::new();
        }
        let rows = read::all(data);
        let steps = Ticket::with_steps(conn, &rows);
        let needs = Needs::of(conn, &rows);
        let parents = parents(&rows);
        let children = Children::of(&rows);
        let claims = TicketClaims::read(conn);
        rows.iter()
            .filter(|row| plannable(row, &parents))
            .filter_map(|row| row["key"].as_str().map(|key| (row, key)))
            .filter(|(row, key)| {
                Self::fresh(&claims, prs, &steps, key)
                    && needs.blocker(&children, &steps, key).is_none()
                    && (row["category"] != read::PROGRESS
                        || Button { conn, key }.nobody(prs, false))
            })
            .map(|(_, key)| key.to_string())
            .collect()
    }

    fn plan(
        &self,
        reg: &Registry,
        conn: &mut Db,
        run: &TicketRun<'_>,
        data: &Value,
        now: i64,
    ) -> Vec<String> {
        let rows = read::all(data);
        let steps = Ticket::with_steps(conn, &rows);
        let needs = Needs::of(conn, &rows);
        let parents = parents(&rows);
        let prs = TicketPrs::read(conn);
        let children = Children::of(&rows);
        let claims = TicketClaims::read(conn);
        let busy = steps
            .values()
            .filter(|ticket| BUSY.contains(&ticket.id()))
            .count();
        let mut room = self.most().saturating_sub(busy);
        let mut lines = Vec::new();
        for row in rows.iter().filter(|row| plannable(row, &parents)) {
            let key = row["key"].as_str().unwrap_or("");
            let mut planned = Planned {
                key,
                fresh: Self::fresh(&claims, &prs, &steps, key),
                blocked: needs.blocker(&children, &steps, key).is_some(),
                by_hand: row["category"] == read::PROGRESS,
                room,
                idle: None,
            };
            let decision = planned.decide().unwrap_or_else(|NeedsIdle| {
                planned.idle = Some(self.idle(conn, &prs, run.branches, key));
                planned.decide().unwrap_or_default()
            });
            for action in &decision.actions {
                match action {
                    Action::WaitForSibling(key) => {
                        lines.extend(Ticket::of(conn, key).wait(conn, reg, now));
                    }
                    Action::StartSession { key, .. } => {
                        match run.start_by(reg, conn, key, &Value::Null, Who::App, now) {
                            Ok(said) => {
                                keep::Keep::on(conn)
                                    .note_del(REFUSED, key)
                                    .or_log("plan refused note");
                                room -= 1;
                                lines.push(format!("{key}: Plan by itself: {said}"));
                            }
                            Err(why) => {
                                lines
                                    .push(format!("{key}: Plan by itself did not start it: {why}"));
                                if why.whole_mac() {
                                    return lines;
                                }
                                keep::Keep::on(conn)
                                    .note_put(REFUSED, key, &why.to_string())
                                    .or_log("plan refused note");
                            }
                        }
                    }
                    Action::Say(_)
                    | Action::Log(_)
                    | Action::TellToFinish
                    | Action::RestartFix
                    | Action::BeginPlan
                    | Action::Recovered(_)
                    | Action::Report { .. } => {}
                }
            }
        }
        lines
    }

    fn build(
        reg: &Registry,
        conn: &mut Db,
        run: &TicketRun<'_>,
        data: &Value,
        now: i64,
    ) -> Vec<String> {
        let mut lines = Vec::new();
        let mut ready: Vec<Ticket> = Ticket::with_steps(conn, &read::all(data))
            .into_values()
            .filter(|ticket| ticket.id() == "plan_ready")
            .collect();
        ready.sort_by(|one, other| one.key().cmp(other.key()));
        let claims = TicketClaims::read(conn);
        for ticket in ready {
            let key = ticket.key();
            let failed_at = keep::Keep::on(conn)
                .note_get(FAILED_START_NOTE, key)
                .ok()
                .flatten()
                .and_then(|value| value.parse::<i64>().ok());
            let decision = Ready {
                key,
                held: claims.held(key),
                failed_at,
                now,
            }
            .decide();
            if decision.actions.is_empty() {
                continue;
            }
            let shared = Arc::new(reg.clone());
            let built = BuildStart {
                run,
                reg: &shared,
                key,
                who: Who::App,
                version: &Value::Null,
                why: "Build by itself",
                now,
            }
            .start(conn);
            lines.push(match built {
                Ok(said) => {
                    keep::Keep::on(conn)
                        .note_del(FAILED_START_NOTE, key)
                        .or_log("clear failed start note");
                    format!("{key}: Build by itself: {said}")
                }
                Err(why) => {
                    keep::Keep::on(conn)
                        .note_put(FAILED_START_NOTE, key, &now.to_string())
                        .or_log("keep failed start note");
                    format!("{key}: Build by itself did not build it: {why}")
                }
            });
        }
        lines
    }

    pub fn follow(
        &self,
        reg: &Registry,
        conn: &mut Db,
        run: &TicketRun<'_>,
        data: &Value,
        now: i64,
    ) -> Vec<String> {
        if !self.working(now) {
            return Vec::new();
        }
        let mut lines = Vec::new();
        if self.switch("auto_plan") {
            lines.extend(self.plan(reg, conn, run, data, now));
        }
        if self.switch("auto_build") {
            lines.extend(Self::build(reg, conn, run, data, now));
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
