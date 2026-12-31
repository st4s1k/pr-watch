use prw_core::config::Settings;
use prw_core::githost::GitHost;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use prw_core::log::{self, OrLog};
use prw_core::session::Kind;
use prw_core::state::State;
use prw_core::table::Who;
use prw_sessions::handover::Handover;
use prw_sessions::lane::Direct;
use prw_store::keep;
use prw_store::registry::Registry;
use prw_store::store::Db;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::branches::Branches;
use crate::buildstart::BuildStart;
use crate::buildwaits::{BuildWaits, NotStarted};
use crate::button::Button;
use crate::children::Children;
use crate::decision::Action;
use crate::failedstart::FailedStart;
use crate::madeinchat::MadeInChat;
use crate::order::Needs;
use crate::rules::auto::{
    AutoCategory, AutoFresh, AutoPlan, AutoRow, JiraHold, NeedsIdle, Planned, Ready, ReadyTicket,
};
use crate::rules::unblock::Unblocks;
use crate::step::Step;
use crate::stoppedstarts::StoppedStarts;
use crate::testing::Testing;
use crate::ticket::{Ticket, TicketGate};
use crate::ticketclaims::TicketClaims;
use crate::ticketrun::TicketRun;
use crate::unblocking::Unblocking;
use crate::unblockpress::UnblockPress;
use crate::unread::Unread;
use crate::who::OnTicket;
use crate::{prs::TicketPrs, read};

const DEFAULT_AT_ONCE: u64 = 1;
const REFUSED: &str = "plan-refused";

pub struct Auto<'a> {
    pub state_dir: &'a StateDir,
}

pub(crate) fn ordinal(n: usize) -> String {
    AutoPlan::ordinal(n)
}

pub(crate) fn queued(place: usize, most: usize) -> Value {
    json!({"kind": "queued", "tone": "", "text": format!("Queued · {}", ordinal(place)),
        "title": format!("PR Watch plans it when a session is free (Sessions at once: {most})")})
}

pub(crate) fn refused(why: &str) -> Value {
    json!({"kind": "waits", "tone": "", "text": format!("Plan by itself could not start it: {why}"),
        "title": "PR Watch tries again at the next check"})
}

#[derive(Default)]
struct Builds {
    lines: Vec<String>,
    waiting: Vec<NotStarted>,
}

struct AutoReads<'a> {
    conn: &'a Db,
    steps: &'a HashMap<String, Ticket>,
    needs: &'a Needs,
    prs: &'a TicketPrs,
    children: &'a Children<'a>,
    claims: &'a TicketClaims,
    made_in_chat: &'a MadeInChat,
    check_nobody: bool,
    released: &'a HashSet<String>,
}

impl Auto<'_> {
    fn rows_of<'a>(reads: &AutoReads<'_>, rows: &[&'a Value]) -> Vec<AutoRow<'a>> {
        rows.iter()
            .map(|row| {
                let key = row["key"].as_str().unwrap_or("");
                let category = if row["category"] == read::TODO {
                    AutoCategory::Todo
                } else if row["category"] == read::PROGRESS {
                    AutoCategory::Progress
                } else {
                    AutoCategory::Other
                };
                let title = row["title"].as_str().unwrap_or("");
                let freshness = if !Self::fresh(reads, key, title) {
                    AutoFresh::Seen
                } else if reads
                    .needs
                    .blocker(reads.children, reads.steps, key)
                    .is_some()
                {
                    AutoFresh::SiblingBlocked
                } else {
                    AutoFresh::Open
                };
                let mine = row["mine"] == true;
                let active_sprint = row["sprint"]["state"] == "active";
                let nobody_on_progress = !reads.check_nobody
                    || category != AutoCategory::Progress
                    || !mine
                    || !active_sprint
                    || freshness != AutoFresh::Open
                    || Button {
                        conn: reads.conn,
                        key,
                    }
                    .nobody(reads.prs, false);
                AutoRow {
                    key,
                    parent: row["parent"]["key"].as_str(),
                    story: prw_store::claimed::story_in(row),
                    mine,
                    category,
                    active_sprint,
                    blockers: read::blockers(row).collect(),
                    jira_hold: if read::held_in_jira(row) && !reads.released.contains(key) {
                        JiraHold::Held
                    } else {
                        JiraHold::Clear
                    },
                    freshness,
                    nobody_on_progress,
                }
            })
            .collect()
    }

    fn fresh(reads: &AutoReads<'_>, key: &str, title: &str) -> bool {
        !reads.steps.contains_key(key)
            && !reads.claims.held(key)
            && !reads.made_in_chat.has(key, title)
            && !reads.prs.has_any(key)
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
        let enabled = self.switch("auto_plan");
        let read_ok = data["failedAt"].is_null();
        if !AutoPlan::can_queue(enabled, read_ok) {
            return Vec::new();
        }
        let rows = read::all(data);
        let steps = Ticket::with_steps(conn, &rows);
        let needs = Needs::of(conn, &rows);
        let children = Children::of(&rows);
        let (Ok(claims), Ok(made_in_chat)) = (TicketClaims::read(conn), MadeInChat::read(conn))
        else {
            return Vec::new();
        };
        let released = self.released(data, prs);
        let reads = AutoReads {
            conn,
            steps: &steps,
            needs: &needs,
            prs,
            children: &children,
            claims: &claims,
            made_in_chat: &made_in_chat,
            check_nobody: true,
            released: &released,
        };
        let snapshots = Self::rows_of(&reads, &rows);
        AutoPlan { rows: &snapshots }.queue()
    }

    pub(crate) fn released(&self, data: &Value, prs: &TicketPrs) -> HashSet<String> {
        if !self.switch("auto_plan") {
            return HashSet::new();
        }
        let testing = Testing::given(self.state_dir);
        let rows = Unblocking::rows_of(data, &testing, prs);
        let unblocks = Unblocks { rows: &rows };
        let cleared: HashSet<&str> = rows
            .iter()
            .filter(|row| {
                unblocks
                    .signal(row)
                    .is_some_and(|signal| signal.clears_by_itself())
            })
            .map(|row| row.key)
            .collect();
        read::all(data)
            .into_iter()
            .filter(|row| row["mine"] == true && row["sprint"]["state"] == "active")
            .filter_map(|row| row["key"].as_str())
            .filter(|key| cleared.contains(key))
            .map(String::from)
            .collect()
    }

    fn plan(
        &self,
        reg: &Registry,
        conn: &mut Db,
        run: &TicketRun<'_>,
        data: &Value,
        now: i64,
        shelf: &prw_pr::pictureshelf::PictureShelf,
    ) -> Result<Vec<String>, Unread> {
        let rows = read::all(data);
        let steps = Ticket::with_steps(conn, &rows);
        let needs = Needs::of(conn, &rows);
        let claims = TicketClaims::read(conn).map_err(Unread::Claims)?;
        let made_in_chat = MadeInChat::read(conn).map_err(Unread::MadeInChat)?;
        let prs = TicketPrs::read_checked_on(conn, shelf).map_err(Unread::PullRequests)?;
        let children = Children::of(&rows);
        let busy = steps
            .values()
            .filter(|ticket| AutoPlan::is_busy(ticket.id()))
            .count();
        let mut room = AutoPlan::room(self.most(), busy);
        let released = self.released(data, &prs);
        let reads = AutoReads {
            conn,
            steps: &steps,
            needs: &needs,
            prs: &prs,
            children: &children,
            claims: &claims,
            made_in_chat: &made_in_chat,
            check_nobody: false,
            released: &released,
        };
        let snapshots = Self::rows_of(&reads, &rows);
        let plan = AutoPlan { rows: &snapshots };
        let mut lines = UnblockPress { board: run.jira }.unflag_released(&rows, &released);
        for row in snapshots.iter().filter(|row| plan.plannable(row)) {
            let mut planned = Planned {
                key: row.key,
                fresh: row.freshness != AutoFresh::Seen,
                blocked: row.freshness == AutoFresh::SiblingBlocked,
                by_hand: row.category == AutoCategory::Progress,
                room,
                idle: None,
            };
            let decision = planned.decide().unwrap_or_else(|NeedsIdle| {
                planned.idle = Some(self.idle(conn, &prs, run.branches, row.key));
                planned.decide().unwrap_or_default()
            });
            for action in &decision.actions {
                match action {
                    Action::WaitForSibling(key) => {
                        lines.extend(Ticket::of(conn, key).wait(conn, reg, now));
                    }
                    Action::StartSession { key, .. } => {
                        match run.start_by(reg, conn, key, None, Who::App, now) {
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
                                    return Ok(lines);
                                }
                                keep::Keep::on(conn)
                                    .note_put(REFUSED, key, &why.to_string())
                                    .or_log("plan refused note");
                            }
                        }
                    }
                    Action::Say(_)
                    | Action::Log(_)
                    | Action::TellOwed(_)
                    | Action::RestartFix
                    | Action::BeginPlan
                    | Action::MirrorRound
                    | Action::Recovered(_)
                    | Action::Report { .. } => {}
                }
            }
        }
        Ok(lines)
    }

    fn build(
        reg: &Registry,
        conn: &mut Db,
        run: &TicketRun<'_>,
        data: &Value,
        now: i64,
    ) -> Result<Builds, Unread> {
        let mut builds = Builds::default();
        let steps = Ticket::with_steps(conn, &read::all(data));
        let ready = Ready::sorted_keys(steps.iter().map(|(key, ticket)| ReadyTicket {
            key: key.as_str(),
            step_id: ticket.id(),
        }));
        let claims = TicketClaims::read(conn).map_err(Unread::Claims)?;
        for key in ready {
            let key = key.as_str();
            let held = claims.held(key);
            let failed_at = FailedStart { unit: key }.at(conn);
            let decision = Ready {
                key,
                held,
                failed_at,
                now,
            }
            .decide();
            if decision.actions.is_empty() {
                if !held {
                    builds.waiting.push(NotStarted {
                        key: key.to_string(),
                        refused: None,
                    });
                }
                continue;
            }
            let shared = Arc::new(reg.clone());
            let built = BuildStart {
                run,
                reg: &shared,
                key,
                who: Who::App,
                version: None,
                why: "Build by itself",
                now,
            }
            .start(conn);
            builds.lines.push(match built {
                Ok(said) => {
                    FailedStart { unit: key }.clear(conn);
                    format!("{key}: Build by itself: {said}")
                }
                Err(why) => {
                    FailedStart { unit: key }.keep(conn, now);
                    builds.waiting.push(NotStarted {
                        key: key.to_string(),
                        refused: Some(why.to_string()),
                    });
                    format!("{key}: Build by itself did not build it: {why}")
                }
            });
        }
        Ok(builds)
    }

    #[cfg(test)]
    pub fn follow(
        &self,
        reg: &Registry,
        conn: &mut Db,
        run: &TicketRun<'_>,
        data: &Value,
        now: i64,
    ) -> Vec<String> {
        self.follow_on(
            reg,
            conn,
            run,
            data,
            now,
            &prw_pr::pictureshelf::PictureShelf::new(),
        )
    }

    fn gate_kind(resume_to: Step) -> Kind {
        match resume_to {
            Step::Build | Step::Test | Step::Pr => Kind::Build,
            Step::Read
            | Step::Plan
            | Step::Waits
            | Step::PlanReady
            | Step::Finishing
            | Step::Local
            | Step::MovingJira
            | Step::YourCall
            | Step::Done
            | Step::Over
            | Step::NotYours
            | Step::Stopped
            | Step::WaitingForGate => Kind::Plan,
        }
    }

    fn resume_one_gated(
        reg: &Registry,
        conn: &mut Db,
        run: &TicketRun<'_>,
        key: &str,
        now: i64,
    ) -> Option<String> {
        let ticket = Ticket::of(conn, key);
        let gate = match ticket.gate(conn) {
            Ok(gate) => gate,
            Err(why) => return Some(format!("{key}: gate note unread: {why}")),
        };
        let resume_to = gate
            .as_ref()
            .and_then(TicketGate::resume_step)
            .unwrap_or(Step::Read);
        match Handover::gate_for(
            conn,
            run.state_dir,
            Self::gate_kind(resume_to),
            now,
            run.claude,
            run.notifier,
        ) {
            Ok(Some(still_held)) => {
                let updated = TicketGate {
                    resume_to: resume_to.def().id.to_string(),
                    limit: still_held.limit.to_string(),
                    until: still_held.until,
                };
                ticket
                    .keep_gate(conn, &updated)
                    .or_log("update ticket gate");
                return None;
            }
            Err(why) => return Some(format!("{key}: gate check failed: {why}")),
            Ok(None) => {}
        }
        if let Err(why) = ticket.leave_gate(conn, reg, resume_to, Who::App, None, now) {
            return Some(format!("{key}: did not leave Waiting for gate: {why}"));
        }
        let started = match resume_to {
            Step::Read | Step::Plan | Step::Build | Step::Test => {
                match Ticket::of(conn, key).last_session(conn) {
                    Ok(Some(last)) => run
                        .pick_up(conn, key, &last)
                        .map(|id| format!("{key}: resumed, session {id} goes on")),
                    Ok(None) => run.fresh_plan_in(&Direct::on(conn), key),
                    Err(why) => Err(why),
                }
            }
            Step::PlanReady
            | Step::Pr
            | Step::Waits
            | Step::Finishing
            | Step::Local
            | Step::MovingJira
            | Step::YourCall
            | Step::Done
            | Step::Over
            | Step::NotYours
            | Step::Stopped
            | Step::WaitingForGate => {
                return Some(format!(
                    "{key}: usage gate reopened, back to {}",
                    resume_to.def().word
                ));
            }
        };
        match started {
            Ok(said) => Some(format!("{key}: usage gate reopened: {said}")),
            Err(why) => {
                if let Some(held) = why.gate_hold() {
                    Ticket::of(conn, key)
                        .hold_for_gate(conn, reg, resume_to, held, now)
                        .or_log("hold ticket for gate");
                    return None;
                }
                let restore = gate.unwrap_or(TicketGate {
                    resume_to: resume_to.def().id.to_string(),
                    limit: "usage gate".into(),
                    until: now + 300,
                });
                let held = prw_sessions::Held {
                    limit: "usage gate",
                    until: restore.until,
                };
                let ticket = Ticket::of(conn, key);
                ticket
                    .hold_for_gate(conn, reg, resume_to, &held, now)
                    .or_log("restore ticket gate");
                ticket.keep_gate(conn, &restore).or_log("keep ticket gate");
                Some(format!(
                    "{key}: usage gate reopened, session did not start: {why}"
                ))
            }
        }
    }

    fn resume_gated(
        reg: &Registry,
        conn: &mut Db,
        run: &TicketRun<'_>,
        data: &Value,
        now: i64,
    ) -> Vec<String> {
        let rows = read::all(data);
        let steps = Ticket::with_steps(conn, &rows);
        let mut keys: Vec<String> = steps
            .iter()
            .filter(|(_, ticket)| ticket.step() == Some(Step::WaitingForGate))
            .map(|(key, _)| key.clone())
            .collect();
        keys.sort();
        keys.iter()
            .filter_map(|key| Self::resume_one_gated(reg, conn, run, key, now))
            .collect()
    }

    pub fn follow_on(
        &self,
        reg: &Registry,
        conn: &mut Db,
        run: &TicketRun<'_>,
        data: &Value,
        now: i64,
        shelf: &prw_pr::pictureshelf::PictureShelf,
    ) -> Vec<String> {
        let working = self.working(now);
        let mut lines = Vec::new();
        let mut stopped = StoppedStarts::default();
        if working {
            lines.extend(Self::resume_gated(reg, conn, run, data, now));
        }
        if working && self.switch("auto_plan") {
            match self.plan(reg, conn, run, data, now, shelf) {
                Ok(planned) => lines.extend(planned),
                Err(unread) => {
                    lines.push(StoppedStarts::line(&unread));
                    stopped.plan = Some(unread);
                }
            }
        }
        let built = if working && self.switch("auto_build") {
            Self::build(reg, conn, run, data, now)
        } else {
            Ok(Builds::default())
        };
        match built {
            Ok(builds) => {
                lines.extend(builds.lines);
                let waits = BuildWaits {
                    state_dir: self.state_dir,
                    now,
                };
                if let Err(why) = waits.follow(conn, builds.waiting) {
                    lines.push(Unread::BuildWaits(why).line("none is counted"));
                }
            }
            Err(unread) => {
                lines.push(StoppedStarts::line(&unread));
                stopped.build = Some(unread);
            }
        }
        if working {
            stopped.tell(self.state_dir);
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
