use std::time::Instant;

use prw_core::jira::Fail;
use prw_core::log::{self, OrLog};
use prw_core::session::Kind;
use prw_core::ticketboard::{RoundMe, TicketBoard};
use prw_errors::Report;
use prw_pr::check::JiraStep;
use prw_sessions::handover::Handover;
use prw_sessions::keys::Keys;
use prw_sessions::launch::Launcher;
use prw_sessions::record::Record;
use prw_sessions::worked::Worked;
use prw_store::registry::Registry;
use prw_store::store::Db;
use prw_types::clock;
use prw_types::statedir::StateDir;
use serde_json::Value;

use crate::auto::Auto;
use crate::back::Back;
use crate::branches::{Branches, PrefetchedBranches};
use crate::columns::Columns;
use crate::ended::Ended;
use crate::finishlate::FinishLate;
use crate::flow;
use crate::mergeafters::MergeAfters;
use crate::moves::Moves;
use crate::newcomments::NewComments;
use crate::onbase::OnBase;
use crate::others::Others;
use crate::parts::Parts;
use crate::read::Read;
use crate::remind::Remind;
use crate::reread::Reread;
use crate::storylines::StoryLines;
use crate::strays::Strays;
use crate::testing::Testing;
use crate::ticketrun::TicketRun;
use crate::triage::Triage;

const SOURCE: &str = "tickets";

#[derive(Default)]
pub struct Kept {
    pub tickets: Value,
    statuses: Value,
}

pub enum RoundFetch {
    Skipped(&'static str),
    Failed {
        fail: Fail,
        seconds: f64,
    },
    Done {
        statuses: Option<Value>,
        result: Result<Value, Fail>,
        seconds: f64,
    },
}

pub struct Fetched {
    statuses: Option<Value>,
    result: Result<Value, Fail>,
    began: Instant,
}

pub struct Check<'a> {
    pub run: &'a TicketRun<'a>,
    pub now: i64,
}

impl Check<'_> {
    fn failed_read(&self, conn: &mut Db, fail: &Fail, began: Instant) -> JiraStep {
        self.failed_read_after(conn, fail, clock::elapsed(began))
    }

    fn failed_read_after(&self, conn: &mut Db, fail: &Fail, seconds: f64) -> JiraStep {
        Self::failed_read_at(self.run.state_dir, self.now, conn, fail, seconds)
    }

    fn failed_read_at(
        state_dir: &StateDir,
        now: i64,
        conn: &mut Db,
        fail: &Fail,
        seconds: f64,
    ) -> JiraStep {
        let mut data = Read::kept(conn);
        data["failedAt"] = Value::String(clock::stamp(now));
        data["refused"] = Value::Bool(matches!(fail, Fail::Refused(_)));
        Read::keep(conn, &data);
        if !fail.is_network() {
            let mut error = Report::new(SOURCE, "error", "My tickets' read of Jira failed");
            error.detail = Some(fail.to_string());
            error.fix_hint = Some("It is tried again at the next check.".into());
            error.send(state_dir);
        }
        JiraStep {
            state: "failed",
            summary: "Jira did not answer".into(),
            lines: vec![(fail.to_string(), true)],
            seconds,
        }
    }

    pub fn fetch_for_round(
        state_dir: &StateDir,
        kept: &Kept,
        board: &dyn TicketBoard,
        me: Option<&RoundMe>,
        now: i64,
    ) -> RoundFetch {
        let _part = tracing::info_span!(
            target: "spans",
            "check.part",
            step = "jira",
            part = "jira_fetch"
        )
        .entered();
        let began = clock::begin();
        let (testing, statuses) = Testing::fetch(state_dir, &kept.statuses, board, now);
        let result = Read::fetch_with(board, &kept.tickets, now, &testing, me);
        RoundFetch::Done {
            statuses,
            result,
            seconds: clock::elapsed(began),
        }
    }

    pub fn run(&self, reg: &Registry, conn: &mut Db, board: &dyn TicketBoard) -> JiraStep {
        self.run_with(reg, conn, board, None, None, None)
    }

    fn read_here(
        &self,
        conn: &mut Db,
        board: &dyn TicketBoard,
        me: Option<&RoundMe>,
    ) -> Result<(Value, f64), JiraStep> {
        let began = clock::begin();
        match board.check_login() {
            Ok(()) => {}
            Err(Fail::NoSite(_)) => return Err(JiraStep::skipped("not set up")),
            Err(Fail::NoLogin(_)) => {
                return Err(JiraStep::skipped(
                    "no Jira login: paste a token in Settings › Jira",
                ))
            }
            Err(fail) => return Err(self.failed_read(conn, &fail, began)),
        }
        let _part = tracing::info_span!(
            target: "spans",
            "check.part",
            step = "jira",
            part = "jira_fetch"
        )
        .entered();
        let testing = Testing::read(self.run.state_dir, conn, board);
        match Read::fetch_with(board, &Read::kept(conn), self.now, &testing, me) {
            Ok(data) => Ok((data, clock::elapsed(began))),
            Err(fail) => Err(self.failed_read(conn, &fail, began)),
        }
    }

    pub fn run_with(
        &self,
        reg: &Registry,
        conn: &mut Db,
        board: &dyn TicketBoard,
        prefetched: Option<RoundFetch>,
        branches_prefetched: Option<&PrefetchedBranches<'_>>,
        me: Option<&RoundMe>,
    ) -> JiraStep {
        let Self { now, .. } = *self;
        Worked::of(self.run.state_dir).drop_lapsed(conn, now);
        let run = &TicketRun {
            jira: Some(board),
            ..*self.run
        };
        let TicketRun {
            state_dir,
            sessions,
            programs,
            claude,
            notifier,
            branches,
            ..
        } = *run;
        let (data, fetch_seconds) = match prefetched {
            Some(RoundFetch::Skipped(why)) => return JiraStep::skipped(why),
            Some(RoundFetch::Failed { fail, seconds }) => {
                return self.failed_read_after(conn, &fail, seconds);
            }
            Some(RoundFetch::Done {
                statuses,
                result,
                seconds,
            }) => {
                if let Some(put) = statuses {
                    Testing::keep(conn, &put);
                }
                match result {
                    Ok(data) => (data, seconds),
                    Err(fail) => return self.failed_read_after(conn, &fail, seconds),
                }
            }
            None => match self.read_here(conn, board, me) {
                Ok(read) => read,
                Err(step) => return step,
            },
        };
        let follow_began = clock::begin();
        let _part = tracing::info_span!(
            target: "spans",
            "check.part",
            step = "jira",
            part = "jira_follow"
        )
        .entered();
        macro_rules! tt {
            ($name:expr, $e:expr $(,)?) => {{
                let _p = tracing::info_span!(target: "spans", "check.part", step = "jira", part = concat!("f/", $name)).entered();
                $e
            }};
        }
        tt!("keep", Read::keep(conn, &data));
        tt!(
            "columns",
            Columns::follow(state_dir, conn, board, &data, now)
        );
        tt!("keys", Keys { state_dir, conn }.renew(&data));
        prw_errors::Record::recovered(state_dir, SOURCE);
        let mut lines = tt!(
            "branches",
            Branches {
                state_dir,
                branches,
            }
            .look_with(conn, &data, branches_prefetched)
        );
        lines.extend(tt!(
            "merged",
            StoryLines { state_dir, now }.follow(conn, board, &data, branches_prefetched)
        ));
        lines.extend(tt!(
            "flow",
            flow::Flow { run, reg, now }.follow(conn, &data)
        ));
        tt!("close_done", Others::close_done(state_dir, conn, &data));
        let claims = run.claims();
        lines.extend(tt!(
            "moves",
            Moves { state_dir }.follow(reg, conn, board, &claims, &data, now)
        ));
        lines.extend(tt!(
            "auto",
            Auto { state_dir }.follow(reg, conn, run, &data, now)
        ));
        lines.extend(tt!(
            "ended",
            Ended { state_dir }.follow(reg, conn, run, &data, now)
        ));
        let launcher = run.launcher();
        lines.extend(tt!(
            "handover",
            Self::handover_limited(conn, &launcher, now)
        ));
        lines.extend(tt!("parts", Parts { run }.follow(conn, &data)));
        lines.extend(tt!("onbase", OnBase::follow(conn, run)));
        lines.extend(tt!("back", Back { board, data: &data }.follow(conn, run)));
        lines.extend(tt!(
            "triage",
            Triage::follow(state_dir, conn, board, claude, notifier, &data, now,)
        ));
        lines.extend(tt!(
            "finishlate",
            FinishLate {
                state_dir,
                sessions,
                programs,
                now,
            }
            .run(reg, conn),
        ));
        lines.extend(tt!("reread", Reread { run, now }.run(reg, conn)));
        lines.extend(tt!(
            "strays",
            Strays {
                sessions,
                data: &data,
                now,
            }
            .end(conn),
        ));
        lines.extend(tt!(
            "newcomments",
            NewComments {
                board,
                data: &data,
                now,
            }
            .follow(reg, conn),
        ));
        tt!("mergeafters", MergeAfters { board }.follow(conn));
        lines.extend(tt!("remind", Remind { run }.run(reg, conn, now)));
        let count = data["rows"].as_array().map_or(0, Vec::len);
        log::action(&format!(
            "tt-by-ticket {}",
            crate::prs::TT_BY_TICKET.load(std::sync::atomic::Ordering::Relaxed)
        ));
        log::action(&format!(
            "tickets: {count} tickets read from Jira, {} moves",
            lines.len()
        ));
        JiraStep {
            state: "done",
            summary: format!("{count} tickets"),
            lines: lines.into_iter().map(|line| (line, false)).collect(),
            seconds: fetch_seconds + clock::elapsed(follow_began),
        }
    }

    fn handover_limited(conn: &mut Db, launcher: &Launcher, now: i64) -> Vec<String> {
        let mut lines = Vec::new();
        let live: Vec<Record> = Record::live(conn)
            .unwrap_or_default()
            .into_iter()
            .filter(|one| matches!(one.kind, Kind::Plan | Kind::Build | Kind::Local))
            .collect();
        for session in live {
            let Some(said) = Handover::log_hit_limit(&session) else {
                continue;
            };
            if let Ok(Some(next_id)) = Handover::continue_on_other(launcher, conn, &session, now) {
                let reset = now + 3600;
                prw_sessions::planhold::PlanHold::set(conn, session.cli, reset)
                    .or_log("plan-until note");
                let line = format!(
                    "{}: {} hit its limit ({said}), continued as {next_id}",
                    session.key,
                    session.cli.name()
                );
                log::action(&line);
                lines.push(line);
            }
        }
        lines
    }

    pub fn read_kept(conn: &Db) -> Kept {
        Kept {
            tickets: Read::kept(conn),
            statuses: Testing::kept(conn),
        }
    }

    pub fn is_young(kept: &Kept, now: i64) -> bool {
        kept.tickets["at"]
            .as_str()
            .and_then(clock::parse)
            .is_some_and(|at| now - at < 60)
            && kept.tickets["failedAt"].is_null()
    }

    pub fn fetch_now(&self, kept: &Kept, board: &dyn TicketBoard) -> Option<Fetched> {
        let _part = tracing::info_span!(
            target: "spans",
            "check.part",
            step = "jira",
            part = "jira_fetch"
        )
        .entered();
        let began = clock::begin();
        if board.check_login().is_err() {
            return None;
        }
        let (testing, statuses) =
            Testing::fetch(self.run.state_dir, &kept.statuses, board, self.now);
        let result = Read::fetch(board, &kept.tickets, self.now, &testing);
        Some(Fetched {
            statuses,
            result,
            began,
        })
    }

    pub fn apply_fetched(&self, conn: &mut Db, fetched: Fetched) {
        Self::apply_fetched_at(self.run.state_dir, self.now, conn, fetched);
    }

    pub fn apply_fetched_at(state_dir: &StateDir, now: i64, conn: &mut Db, fetched: Fetched) {
        if let Some(put) = fetched.statuses {
            Testing::keep(conn, &put);
        }
        match fetched.result {
            Ok(data) => {
                Read::keep(conn, &data);
                Others::close_done(state_dir, conn, &data);
            }
            Err(fail) => {
                Self::failed_read_at(state_dir, now, conn, &fail, clock::elapsed(fetched.began));
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/check.rs"]
mod tests;
