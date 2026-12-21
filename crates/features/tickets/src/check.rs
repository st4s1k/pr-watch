use std::sync::Arc;
use std::time::Instant;

use prw_core::jira::Fail;
use prw_core::log::{self, OrLog};
use prw_core::session::Kind;
use prw_core::ticketboard::{RoundMe, RoundUpdated, TicketBoard};
use prw_pr::check::JiraStep;
use prw_sessions::handover::{Continued, Handover};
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
use crate::followed::Followed;
use crate::mergeafters::MergeAfters;
use crate::moves::Moves;
use crate::newcomments::NewComments;
use crate::onbase::OnBase;
use crate::others::Others;
use crate::parts::Parts;
use crate::read::Read;
use crate::remind::Remind;
use crate::reread::Reread;
use crate::rules::check::{
    ApplyOutcome, FailedRead, FetchApply, HandoverNotice, LoginCheck, TicketAge, SOURCE,
};
use crate::storyfollow::StoryFollow;
use crate::strays::Strays;
use crate::testing::Testing;
use crate::ticketrun::TicketRun;
use crate::triage::Triage;
use crate::wordswait::WordsWait;

#[derive(Default)]
pub struct Kept {
    pub tickets: Arc<Value>,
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
    result: Result<Arc<Value>, Fail>,
    began: Instant,
}

#[derive(Default)]
pub struct RoundContext<'a> {
    pub prefetched: Option<RoundFetch>,
    pub branches: Option<&'a PrefetchedBranches<'a>>,
    pub me: Option<&'a RoundMe>,
    pub pictures: Option<&'a prw_pr::pictureshelf::PictureShelf>,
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
        let kept = Read::kept(conn);
        let stamp = clock::stamp(now);
        let failed = FailedRead {
            kept: &kept,
            fail,
            stamp: &stamp,
            seconds,
        };
        Read::keep(conn, Arc::new(failed.updated_kept()));
        if let Some(action) = failed.report_action() {
            action.report(state_dir);
        }
        failed.step()
    }

    pub fn fetch_for_round(
        state_dir: &StateDir,
        kept: Kept,
        board: &dyn TicketBoard,
        me: Option<&RoundMe>,
        updated: Option<&RoundUpdated>,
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
        let result = Read::fetch_with(board, kept.tickets, now, &testing, me);
        if let (Ok(data), Some(slot)) = (&result, updated) {
            let map = data["rows"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|row| {
                    let key = row["key"].as_str()?;
                    let stamp = row["updated"].as_str()?;
                    (!stamp.is_empty()).then(|| (key.to_string(), stamp.to_string()))
                })
                .collect();
            slot.set(map);
        }
        RoundFetch::Done {
            statuses,
            result,
            seconds: clock::elapsed(began),
        }
    }

    pub fn run(&self, reg: &Registry, conn: &mut Db, board: &dyn TicketBoard) -> JiraStep {
        self.run_with(reg, conn, board, RoundContext::default())
    }

    fn read_here(
        &self,
        conn: &mut Db,
        board: &dyn TicketBoard,
        me: Option<&RoundMe>,
    ) -> Result<(Arc<Value>, f64), JiraStep> {
        let began = clock::begin();
        if let Err(fail) = board.check_login() {
            return Err(match LoginCheck::skip_reason(&fail) {
                Some(reason) => JiraStep::skipped(reason),
                None => self.failed_read(conn, &fail, began),
            });
        }
        let _part = tracing::info_span!(
            target: "spans",
            "check.part",
            step = "jira",
            part = "jira_fetch"
        )
        .entered();
        let testing = Testing::read(self.run.state_dir, conn, board);
        match Read::fetch_with(board, Read::kept(conn), self.now, &testing, me) {
            Ok(data) => Ok((Arc::new(data), clock::elapsed(began))),
            Err(fail) => Err(self.failed_read(conn, &fail, began)),
        }
    }

    pub fn run_with(
        &self,
        reg: &Registry,
        conn: &mut Db,
        board: &dyn TicketBoard,
        round: RoundContext<'_>,
    ) -> JiraStep {
        let Self { now, .. } = *self;
        Worked::of(self.run.state_dir).drop_lapsed(conn, now);
        let (data, fetch_seconds) = match round.prefetched {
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
                    Ok(data) => (Arc::new(data), seconds),
                    Err(fail) => return self.failed_read_after(conn, &fail, seconds),
                }
            }
            None => match self.read_here(conn, board, round.me) {
                Ok(read) => read,
                Err(step) => return step,
            },
        };
        let own_shelf = prw_pr::pictureshelf::PictureShelf::new();
        let shelf = round.pictures.unwrap_or(&own_shelf);
        let follow_began = clock::begin();
        let lines = self.follow_all(reg, conn, board, &data, round.branches, shelf);
        let count = data["rows"].as_array().map_or(0, Vec::len);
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

    fn follow_all(
        &self,
        reg: &Registry,
        conn: &mut Db,
        board: &dyn TicketBoard,
        read: &Arc<Value>,
        branches_prefetched: Option<&PrefetchedBranches<'_>>,
        shelf: &prw_pr::pictureshelf::PictureShelf,
    ) -> Vec<String> {
        let Self { now, .. } = *self;
        let run = &TicketRun {
            jira: Some(board),
            ..*self.run
        };
        let TicketRun {
            state_dir,
            sessions,
            programs,
            branches,
            ..
        } = *run;
        let _part = tracing::info_span!(
            target: "spans",
            "check.part",
            step = "jira",
            part = "jira_follow"
        )
        .entered();
        Read::keep(conn, Arc::clone(read));
        let data: &Value = read;
        Worked::of(state_dir).pay(conn, board);
        Columns::follow(state_dir, conn, board, data, now);
        Keys { state_dir, conn }.renew(data);
        prw_errors::Record::recovered(state_dir, SOURCE);
        let (mut lines, listing) = Branches {
            state_dir,
            branches,
        }
        .look_with(conn, data, branches_prefetched);
        let live = Record::live(conn).unwrap_or_default();
        lines.extend(flow::Flow { run, reg, now }.follow_on(conn, data, shelf, &live, &listing));
        lines.extend(self.stories(reg, conn, board, data, branches_prefetched, shelf));
        Others::close_done_on(state_dir, conn, data, shelf, &live);
        lines.extend(Moves { state_dir }.follow_on(reg, conn, run, data, now, shelf));
        lines.extend(Auto { state_dir }.follow_on(reg, conn, run, data, now, shelf));
        lines.extend(Ended { state_dir }.follow_on(reg, conn, run, data, now, shelf));
        let launcher = run.launcher();
        lines.extend(Self::handover_limited(conn, &launcher, &live, now));
        lines.extend(Parts { run }.follow_on(conn, data, shelf));
        lines.extend(OnBase::follow(conn, run));
        lines.extend(Back { board, data }.follow(conn, run));
        lines.extend(Triage::follow_on(run, conn, board, data, now, shelf));
        lines.extend(
            FinishLate {
                state_dir,
                sessions,
                programs,
                now,
            }
            .run(reg, conn),
        );
        lines.extend(Reread { run, now }.run_on(reg, conn, shelf, &live));
        lines.extend(
            Strays {
                sessions,
                data,
                now,
            }
            .end(conn),
        );
        lines.extend(NewComments { board, data, now }.follow(reg, conn));
        MergeAfters { board }.follow(conn);
        lines.extend(Remind { run }.run(reg, conn, now));
        lines
    }

    fn stories(
        &self,
        reg: &Registry,
        conn: &mut Db,
        board: &dyn TicketBoard,
        data: &Value,
        branches: Option<&PrefetchedBranches<'_>>,
        shelf: &prw_pr::pictureshelf::PictureShelf,
    ) -> Vec<String> {
        let Self { run, now, .. } = *self;
        let Followed { mut lines, resume } = StoryFollow {
            state_dir: run.state_dir,
            now,
            limit: FinishLate::limit(reg, run.state_dir),
        }
        .follow_on(conn, board, data, branches.map(|one| one.by_repo), shelf);
        for story in resume {
            lines.extend(WordsWait::resume(run, conn, &story, now));
        }
        lines
    }

    fn handover_limited(
        conn: &mut Db,
        launcher: &Launcher,
        live: &[Record],
        now: i64,
    ) -> Vec<String> {
        const HANDOVER_FAILED: &str = "handover-failed";
        let mut lines = Vec::new();
        let live: Vec<&Record> = live
            .iter()
            .filter(|one| matches!(one.kind, Kind::Plan | Kind::Build | Kind::Local))
            .collect();
        for session in live {
            let Some(said) = Handover::log_hit_limit(session) else {
                continue;
            };
            match Handover::continue_on_other(launcher, conn, session, now) {
                Continued::As(next_id) => {
                    let notice = HandoverNotice {
                        key: &session.key.to_string(),
                        cli_name: session.cli.name(),
                        said: &said,
                        next_id: Some(next_id.as_str()),
                        now,
                    };
                    if let Some((reset, line)) = notice.decide() {
                        prw_sessions::planhold::PlanHold::set(conn, session.cli, reset)
                            .or_log("plan-until note");
                        log::action(&line);
                        lines.push(line);
                    }
                }
                Continued::CouldNot { other, why } => {
                    let prev = prw_store::keep::Keep::on(conn)
                        .note_get(HANDOVER_FAILED, session.id.as_str())
                        .ok()
                        .flatten();
                    if prev.as_deref() != Some(why.as_str()) {
                        prw_store::keep::Keep::on(conn)
                            .note_put(HANDOVER_FAILED, session.id.as_str(), &why)
                            .or_log("handover failed note");
                        let line = format!(
                            "{}: {} hit its limit ({said}), could not go on with {}: {why}",
                            session.key,
                            session.cli.name(),
                            other.name()
                        );
                        log::action(&line);
                        lines.push(line);
                    }
                }
                Continued::NotPossible => {}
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
        TicketAge::is_young(
            kept.tickets["at"].as_str().and_then(clock::parse),
            kept.tickets["failedAt"].is_null(),
            now,
        )
    }

    pub fn fetch_now(&self, kept: Kept, board: &dyn TicketBoard) -> Option<Fetched> {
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
        let result = Read::fetch(board, kept.tickets, self.now, &testing).map(Arc::new);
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
        match FetchApply::decide(&fetched.result) {
            ApplyOutcome::KeepAndClose(data) => {
                Read::keep(conn, Arc::clone(data));
                Others::close_done(state_dir, conn, data);
            }
            ApplyOutcome::Failed(fail) => {
                Self::failed_read_at(state_dir, now, conn, fail, clock::elapsed(fetched.began));
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/check.rs"]
pub(crate) mod tests;
