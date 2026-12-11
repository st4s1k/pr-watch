use std::time::Instant;

use prw_core::cli::provider::Provider;
use prw_core::git::Git;
use prw_core::githost::GitHost;
use prw_core::jira::Fail;
use prw_core::log;
use prw_core::notifier::Notifier;
use prw_core::programs::Programs;
use prw_core::reach::says_network;
use prw_core::session::Kind;
use prw_core::sessions::Sessions;
use prw_core::ticketboard::TicketBoard;
use prw_errors::Report;
use prw_pr::check::JiraStep;
use prw_sessions::handover::Handover;
use prw_sessions::keys::Keys;
use prw_sessions::launch::Launcher;
use prw_sessions::record::Record;
use prw_store::keep;
use prw_store::registry::Registry;
use prw_store::store::Db;
use prw_types::clock;
use prw_types::statedir::StateDir;
use serde_json::Value;

use crate::auto::Auto;
use crate::back::Back;
use crate::branches::Branches;
use crate::claims::Claims;
use crate::columns::Columns;
use crate::ended::Ended;
use crate::finishlate::FinishLate;
use crate::flow;
use crate::mergeafters::MergeAfters;
use crate::mergedlines::MergedLines;
use crate::moves::Moves;
use crate::newcomments::NewComments;
use crate::onbase::OnBase;
use crate::others::Others;
use crate::parts::Parts;
use crate::read::Read;
use crate::remind::Remind;
use crate::reread::Reread;
use crate::strays::Strays;
use crate::testing::Testing;
use crate::ticketrun::TicketRun;
use crate::triage::Triage;

const SOURCE: &str = "tickets";

#[derive(Default)]
pub struct Kept {
    tickets: Value,
    statuses: Value,
}

pub struct Fetched {
    statuses: Option<Value>,
    result: Result<Value, Fail>,
    began: Instant,
}

pub struct Check<'a> {
    pub state_dir: &'a StateDir,
    pub sessions: &'a dyn Sessions,
    pub programs: &'a dyn Programs,
    pub claude: &'a dyn Provider,
    pub notifier: &'a dyn Notifier,
    pub git: Option<&'a dyn Git>,
    pub branches: Option<&'a dyn GitHost>,
    pub reads: Option<&'a dyn GitHost>,
    pub now: i64,
}

impl Check<'_> {
    fn failed_read(&self, conn: &mut Db, fail: &Fail, began: Instant) -> JiraStep {
        let Self { state_dir, now, .. } = *self;
        let mut data = Read::kept(conn);
        data["failedAt"] = Value::String(clock::stamp(now));
        data["refused"] = Value::Bool(matches!(fail, Fail::Refused(_)));
        Read::keep(conn, &data);
        if !says_network(&fail.to_string()) {
            let mut error = Report::new(SOURCE, "error", "My tickets' read of Jira failed");
            error.detail = Some(fail.to_string());
            error.fix_hint = Some("It is tried again at the next check.".into());
            error.send(state_dir);
        }
        JiraStep {
            state: "failed",
            summary: "Jira did not answer".into(),
            lines: vec![(fail.to_string(), true)],
            seconds: clock::elapsed(began),
        }
    }

    pub fn run(&self, reg: &Registry, conn: &mut Db, board: &dyn TicketBoard) -> JiraStep {
        let Self {
            state_dir,
            sessions,
            programs,
            claude,
            notifier,
            git,
            branches,
            reads,
            now,
        } = *self;
        let began = clock::begin();
        match board.check_login() {
            Ok(()) => {}
            Err(Fail::NoLogin(why)) => {
                return JiraStep::skipped(if why.starts_with("no Jira site") {
                    "not set up"
                } else {
                    "no Jira login: run `ticket-workflow jira login`"
                })
            }
            Err(fail) => return self.failed_read(conn, &fail, began),
        }
        let run = TicketRun {
            state_dir,
            sessions,
            programs,
            claude,
            notifier,
            jira: Some(board),
            git,
            branches,
            reads,
        };
        let testing = Testing::read(state_dir, conn, board);
        let data = match Read::fetch(board, &Read::kept(conn), now, &testing) {
            Ok(data) => data,
            Err(fail) => return self.failed_read(conn, &fail, began),
        };
        Read::keep(conn, &data);
        Columns::follow(state_dir, conn, board, &data, now);
        Keys { state_dir, conn }.renew(&data);
        prw_errors::Record::recovered(state_dir, SOURCE);
        let mut lines = Branches {
            state_dir,
            branches,
        }
        .look(conn, &data);
        lines.extend(MergedLines { state_dir, now }.follow(conn, board, &data));
        lines.extend(
            flow::Flow {
                state_dir,
                sessions,
                programs,
                claude,
                notifier,
                jira: Some(board),
                git,
                branches,
                reads,
                reg,
                now,
            }
            .follow(conn, &data),
        );
        Others::close_done(state_dir, conn, &data);
        let claims = Claims {
            state_dir,
            sessions,
            programs,
            claude,
            notifier,
            jira: Some(board),
            git,
            branches,
            reads,
        };
        lines.extend(Moves { state_dir }.follow(reg, conn, board, &claims, &data, now));
        lines.extend(Auto { state_dir }.follow(reg, conn, &run, &data, now));
        lines.extend(Ended { state_dir }.follow(reg, conn, &run, &data, now));
        let launcher = Launcher::of(state_dir, sessions, programs, claude, notifier, Some(board));
        lines.extend(Self::handover_limited(conn, &launcher, now));
        lines.extend(
            Parts {
                state_dir,
                sessions,
                programs,
                claude,
                notifier,
                jira: Some(board),
                git,
                branches,
            }
            .follow(conn, &data),
        );
        lines.extend(OnBase::follow(conn, &run));
        lines.extend(Back { board, data: &data }.follow(conn, &run));
        lines.extend(Triage::follow(
            state_dir, conn, board, claude, notifier, &data, now,
        ));
        lines.extend(
            FinishLate {
                state_dir,
                sessions,
                programs,
                jira: Some(board),
                now,
            }
            .run(reg, conn),
        );
        lines.extend(
            Reread {
                state_dir,
                sessions,
                programs,
                claude,
                notifier,
                jira: Some(board),
                now,
            }
            .run(reg, conn),
        );
        lines.extend(
            Strays {
                sessions,
                data: &data,
                now,
            }
            .end(conn),
        );
        lines.extend(
            NewComments {
                board,
                data: &data,
                now,
            }
            .follow(reg, conn),
        );
        MergeAfters { board }.follow(conn);
        lines.extend(
            Remind {
                state_dir,
                notifier,
            }
            .run(reg, conn, now),
        );
        let count = data["rows"].as_array().map_or(0, Vec::len);
        log::action(&format!(
            "tickets: {count} tickets read from Jira, {} moves",
            lines.len()
        ));
        JiraStep {
            state: "done",
            summary: format!("{count} tickets"),
            lines: lines.into_iter().map(|line| (line, false)).collect(),
            seconds: clock::elapsed(began),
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
                let _ = keep::Keep::on(conn).note_put(
                    "plan-until",
                    session.cli.word(),
                    &reset.to_string(),
                );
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
        let began = clock::begin();
        if board.check_login().is_err() {
            return None;
        }
        let (testing, statuses) = Testing::fetch(self.state_dir, &kept.statuses, board, self.now);
        let result = Read::fetch(board, &kept.tickets, self.now, &testing);
        Some(Fetched {
            statuses,
            result,
            began,
        })
    }

    pub fn apply_fetched(&self, conn: &mut Db, fetched: Fetched) {
        if let Some(put) = fetched.statuses {
            Testing::keep(conn, &put);
        }
        match fetched.result {
            Ok(data) => {
                Read::keep(conn, &data);
                Others::close_done(self.state_dir, conn, &data);
            }
            Err(fail) => {
                self.failed_read(conn, &fail, fetched.began);
            }
        }
    }

    pub fn opened(&self, conn: &mut Db, board: &dyn TicketBoard) {
        let kept = Self::read_kept(conn);
        if !Self::is_young(&kept, self.now) {
            if let Some(fetched) = self.fetch_now(&kept, board) {
                self.apply_fetched(conn, fetched);
            }
        }
    }

    pub fn read_now(&self, conn: &mut Db, board: &dyn TicketBoard) {
        let kept = Self::read_kept(conn);
        if let Some(fetched) = self.fetch_now(&kept, board) {
            self.apply_fetched(conn, fetched);
        }
    }
}

#[cfg(test)]
#[path = "tests/check.rs"]
mod tests;
