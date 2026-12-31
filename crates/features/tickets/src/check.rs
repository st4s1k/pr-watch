use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

use prw_core::jira::Fail;
use prw_core::log::{self, OrLog};
#[cfg(test)]
use prw_core::session::Kind;
use prw_core::ticketboard::{RoundMe, RoundUpdated, TicketBoard};
use prw_pr::check::JiraStep;
use prw_sessions::keys::Keys;
use prw_sessions::launch::Launcher;
use prw_sessions::planhold::PlanHold;
use prw_sessions::record::Record;
use prw_sessions::worked::Worked;
use prw_store::registry::Registry;
use prw_store::store::Db;
use prw_types::clock;
use prw_types::statedir::StateDir;
use prw_types::CommitSha;
use serde_json::Value;
use tracing::Span;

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
use crate::question::Question;
use crate::read::{Read, TicketsRead};
use crate::remind::Remind;
use crate::reread::Reread;
use crate::rules::check::{ApplyOutcome, FailedRead, FetchApply, LoginCheck, TicketAge, SOURCE};
use crate::storyfollow::StoryFollow;
use crate::strays::Strays;
use crate::testing::Testing;
use crate::ticketrun::TicketRun;
use crate::triage::Triage;
use crate::unblocking::Unblocking;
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
        result: Result<TicketsRead, Fail>,
        seconds: f64,
    },
}

pub struct Fetched {
    site: String,
    statuses: Option<Value>,
    result: Result<Arc<Value>, Fail>,
    began: Instant,
}

pub struct RoundContext<'a> {
    pub prefetched: RoundFetch,
    pub branches: Option<&'a PrefetchedBranches<'a>>,
    pub pictures: Option<&'a prw_pr::pictureshelf::PictureShelf>,
    pub main_shas: Option<&'a HashMap<String, CommitSha>>,
}

#[derive(Copy, Clone)]
struct FollowRound<'a> {
    branches: Option<&'a PrefetchedBranches<'a>>,
    shelf: &'a prw_pr::pictureshelf::PictureShelf,
    main_shas: Option<&'a HashMap<String, CommitSha>>,
}

pub struct Check<'a> {
    pub run: &'a TicketRun<'a>,
    pub now: i64,
}

impl Check<'_> {
    fn part(name: &'static str) -> Span {
        tracing::info_span!(target: "spans", "check.part", step = "jira", part = name)
    }

    fn failed_read_after(&self, conn: &mut Db, site: &str, fail: &Fail, seconds: f64) -> JiraStep {
        Self::failed_read_at(self.run.state_dir, self.now, conn, site, fail, seconds)
    }

    fn failed_read_at(
        state_dir: &StateDir,
        now: i64,
        conn: &mut Db,
        site: &str,
        fail: &Fail,
        seconds: f64,
    ) -> JiraStep {
        let kept = Read::kept(conn);
        let failed = FailedRead {
            kept: &kept,
            fail,
            site,
            now,
            seconds,
        };
        Read::keep(conn, Arc::new(failed.updated_kept()));
        if let Some(action) = failed.report_action() {
            action.report(state_dir);
        }
        failed.step()
    }

    pub fn login_for_round(board: &dyn TicketBoard) -> Result<(), RoundFetch> {
        board
            .check_login()
            .map_err(|fail| match LoginCheck::skip_reason(&fail) {
                Some(reason) => RoundFetch::Skipped(reason),
                None => RoundFetch::Failed { fail, seconds: 0.0 },
            })
    }

    pub fn fetch_for_round(
        state_dir: &StateDir,
        kept: Kept,
        board: &dyn TicketBoard,
        me: Option<&RoundMe>,
        updated: Option<&RoundUpdated>,
        now: i64,
    ) -> RoundFetch {
        let _part = Self::part("jira_fetch").entered();
        let began = clock::begin();
        let (testing, statuses) = Testing::fetch(state_dir, &kept.statuses, board, now);
        let result = Read::fetch_with(board, kept.tickets, now, &testing, me);
        if let (Ok(data), Some(slot)) = (&result, updated) {
            let map = data.tickets()["rows"]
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

    pub fn run_with(
        &self,
        reg: &Registry,
        conn: &mut Db,
        board: &dyn TicketBoard,
        round: RoundContext<'_>,
    ) -> JiraStep {
        let Self { now, .. } = *self;
        Worked::of(self.run.state_dir).drop_lapsed(conn, now);
        let (fetched, fetch_seconds) = match round.prefetched {
            RoundFetch::Skipped(why) => return JiraStep::skipped(why),
            RoundFetch::Failed { fail, seconds } => {
                return self.failed_read_after(conn, &board.site(), &fail, seconds);
            }
            RoundFetch::Done {
                statuses,
                result,
                seconds,
            } => {
                if let Some(put) = statuses {
                    Testing::keep(conn, &put);
                }
                match result {
                    Ok(fetched) => (fetched, seconds),
                    Err(fail) => {
                        return self.failed_read_after(conn, &board.site(), &fail, seconds)
                    }
                }
            }
        };
        let own_shelf = prw_pr::pictureshelf::PictureShelf::new();
        let shelf = round.pictures.unwrap_or(&own_shelf);
        let follow_began = clock::begin();
        let (data, lines) = Self::part("jira_follow").in_scope(|| {
            let data = Self::part("keep").in_scope(|| self.keep(conn, board, fetched));
            let lines = self.follow_all(
                reg,
                conn,
                board,
                &data,
                FollowRound {
                    branches: round.branches,
                    shelf,
                    main_shas: round.main_shas,
                },
            );
            (data, lines)
        });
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

    fn keep(&self, conn: &mut Db, board: &dyn TicketBoard, fetched: TicketsRead) -> Arc<Value> {
        let state_dir = self.run.state_dir;
        let data = fetched.keep(conn);
        Worked::of(state_dir).pay(conn, board);
        Columns::follow(state_dir, conn, board, &data, self.now);
        Keys { state_dir, conn }.renew(&data);
        prw_errors::Record::recovered(state_dir, SOURCE);
        data
    }

    fn follow_all(
        &self,
        reg: &Registry,
        conn: &mut Db,
        board: &dyn TicketBoard,
        data: &Value,
        round: FollowRound<'_>,
    ) -> Vec<String> {
        let shelf = round.shelf;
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
        let (mut lines, listing) = Branches {
            state_dir,
            branches,
        }
        .look_with(conn, data, round.branches);
        let live = match Record::live(conn) {
            Ok(live) => live,
            Err(why) => {
                log::action(&format!(
                    "tickets: the sessions could not be read, nothing followed in this check: {why}"
                ));
                return lines;
            }
        };
        Self::part("left_open_questions")
            .in_scope(|| Question::close_left_open(reg, conn, now))
            .or_log("close questions left open at the end");
        lines.extend(Self::part("flow").in_scope(|| {
            flow::Flow { run, reg, now }.follow_on(conn, data, shelf, &live, &listing)
        }));
        lines.extend(
            Self::part("stories")
                .in_scope(|| self.stories(reg, conn, board, data, round.branches, shelf)),
        );
        Self::part("others")
            .in_scope(|| Others::close_done_on(state_dir, conn, data, shelf, &live));
        lines.extend(
            Self::part("moves")
                .in_scope(|| Moves { state_dir }.follow_on(reg, conn, run, data, now, shelf)),
        );
        lines.extend(
            Self::part("auto")
                .in_scope(|| Auto { state_dir }.follow_on(reg, conn, run, data, now, shelf)),
        );
        lines.extend(
            Self::part("ended")
                .in_scope(|| Ended { state_dir }.follow_on(reg, conn, run, data, now, shelf)),
        );
        lines.extend(
            Self::part("handover")
                .in_scope(|| Self::handover_limited(conn, &run.launcher(), &live, now)),
        );
        lines.extend(
            Self::part("parts").in_scope(|| Parts { run }.follow_on(reg, conn, data, shelf, now)),
        );
        lines.extend(Self::part("on_base").in_scope(|| OnBase::follow(conn, run, round.main_shas)));
        lines.extend(Self::part("back").in_scope(|| Back { board, data }.follow(conn, run)));
        lines.extend(
            Self::part("triage").in_scope(|| Triage::follow_on(run, conn, board, data, now, shelf)),
        );
        lines.extend(Self::part("finish_late").in_scope(|| {
            FinishLate {
                state_dir,
                sessions,
                programs,
                now,
            }
            .run(reg, conn)
        }));
        lines.extend(
            Self::part("reread").in_scope(|| Reread { run, now }.run_on(reg, conn, shelf, &live)),
        );
        lines.extend(Self::part("strays").in_scope(|| {
            Strays {
                sessions,
                data,
                now,
            }
            .end(conn)
        }));
        lines.extend(self.comment_followers(reg, conn, board, data, shelf));
        Self::part("merge_afters").in_scope(|| MergeAfters { board }.follow(conn));
        lines.extend(Self::part("remind").in_scope(|| Remind { run }.run(reg, conn, shelf, now)));
        lines
    }

    fn comment_followers(
        &self,
        reg: &Registry,
        conn: &mut Db,
        board: &dyn TicketBoard,
        data: &Value,
        shelf: &prw_pr::pictureshelf::PictureShelf,
    ) -> Vec<String> {
        let run = &TicketRun {
            jira: Some(board),
            ..*self.run
        };
        let mut lines = Self::part("new_comments").in_scope(|| {
            NewComments {
                board,
                data,
                now: self.now,
            }
            .follow(reg, conn)
        });
        lines.extend(
            Self::part("unblocks").in_scope(|| Unblocking { run, data }.follow_on(conn, shelf)),
        );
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
        live.iter()
            .filter(|one| one.kind.on_ticket())
            .filter_map(|one| PlanHold::handover_session(conn, launcher, one, now))
            .collect()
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
        let _part = Self::part("jira_fetch").entered();
        let began = clock::begin();
        if board.check_login().is_err() {
            return None;
        }
        let (testing, statuses) =
            Testing::fetch(self.run.state_dir, &kept.statuses, board, self.now);
        let result = Read::fetch(board, kept.tickets, self.now, &testing).map(Arc::new);
        Some(Fetched {
            site: board.site(),
            statuses,
            result,
            began,
        })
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
                let seconds = clock::elapsed(fetched.began);
                Self::failed_read_at(state_dir, now, conn, &fetched.site, fail, seconds);
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/check.rs"]
pub(crate) mod tests;
