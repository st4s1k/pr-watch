use std::time::Instant;

use prw_core::branches::Branches as CoreBranches;
use prw_core::claudelink::ClaudeLink;
use prw_core::git::Git;
use prw_core::jira::Fail;
use prw_core::jirarest::JiraRest;
use prw_core::notifier::Notifier;
use prw_core::programs::{HostPrograms, Programs};
use prw_core::prreads::PrReads;
use prw_core::reach::says_network;
use prw_core::session::sessionhost::SessionHost;
use prw_core::session::Kind;
use prw_core::sessions::Sessions;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::table::Registry;
use prw_core::ticketboard::TicketBoard;
use prw_core::{clock, keep, log};
use prw_errors::Report;
use prw_pr::check::JiraStep;
use prw_sessions::handover::Handover;
use prw_sessions::keys::Keys;
use prw_sessions::launch::Launcher;
use prw_sessions::record::Record;
use serde_json::Value;

use crate::auto::Auto;
use crate::back::Back;
use crate::branches::Branches;
use crate::claims::Claims;
use crate::columns::Columns;
use crate::ended::Ended;
use crate::finishlate::FinishLate;
use crate::flow;
use crate::mergedlines::MergedLines;
use crate::moves::Moves;
use crate::newcomments::NewComments;
use crate::onbase::OnBase;
use crate::parts::Parts;
use crate::read::Read;
use crate::remind::Remind;
use crate::reread::Reread;
use crate::strays::Strays;
use crate::testing::Testing;
use crate::ticketrun::TicketRun;
use crate::triage::Triage;

const SOURCE: &str = "tickets";

pub struct Check<'a> {
    pub state_dir: &'a StateDir,
    pub sessions: &'a dyn Sessions,
    pub programs: &'a dyn Programs,
    pub claude: &'a dyn ClaudeLink,
    pub notifier: &'a dyn Notifier,
    pub git: Option<&'a dyn Git>,
    pub branches: Option<&'a dyn CoreBranches>,
    pub reads: Option<&'a dyn PrReads>,
    pub now: i64,
}

impl Check<'_> {
    fn failed_read(&self, conn: &mut Connection, fail: &Fail, began: Instant) -> JiraStep {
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

    pub fn run(
        &self,
        reg: &Registry,
        conn: &mut Connection,
        board: &dyn TicketBoard,
        jira: Result<&dyn JiraRest, &Fail>,
    ) -> JiraStep {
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
        let jira = match jira {
            Ok(jira) => jira,
            Err(Fail::NoLogin(why)) => {
                return JiraStep::skipped(if why.starts_with("no Jira site") {
                    "not set up"
                } else {
                    "no Jira login: run `prw jira login`"
                })
            }
            Err(fail) => return self.failed_read(conn, fail, began),
        };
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
        lines.extend(MergedLines { state_dir, now }.follow(conn, jira, &data));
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
        lines.extend(Moves { state_dir }.follow(reg, conn, board, jira, &claims, &data, now));
        lines.extend(Auto { state_dir }.follow(reg, conn, &run, &data, now));
        lines.extend(Ended { state_dir }.follow(conn, &run, &data, now));
        lines.extend(Self::handover_limited(
            state_dir,
            conn,
            self.claude,
            self.notifier,
            Some(board),
            now,
        ));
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
            state_dir, conn, jira, claude, notifier, &data, now,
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
        lines.extend(Remind { state_dir }.run(reg, conn, now));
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

    fn handover_limited(
        state_dir: &StateDir,
        conn: &mut Connection,
        claude: &dyn ClaudeLink,
        notifier: &dyn Notifier,
        board: Option<&dyn TicketBoard>,
        now: i64,
    ) -> Vec<String> {
        let mut lines = Vec::new();
        let live: Vec<Record> = Record::live(conn)
            .unwrap_or_default()
            .into_iter()
            .filter(|one| matches!(one.kind, Kind::Plan | Kind::Build | Kind::Local))
            .collect();
        let host = SessionHost::new(state_dir);
        let launcher = Launcher::of(state_dir, &host, &HostPrograms, claude, notifier, board);
        for session in live {
            let Some(said) = Handover::log_hit_limit(&session) else {
                continue;
            };
            if let Ok(Some(next_id)) = Handover::continue_on_other(&launcher, conn, &session, now) {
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

    pub fn opened(
        &self,
        conn: &mut Connection,
        board: &dyn TicketBoard,
        jira: Result<&dyn JiraRest, &Fail>,
    ) {
        let now = self.now;
        let kept = Read::kept(conn);
        let young = kept["at"]
            .as_str()
            .and_then(clock::parse)
            .is_some_and(|at| now - at < 60)
            && kept["failedAt"].is_null();
        if !young {
            self.read_now(conn, board, jira);
        }
    }

    pub fn read_now(
        &self,
        conn: &mut Connection,
        board: &dyn TicketBoard,
        jira: Result<&dyn JiraRest, &Fail>,
    ) {
        let Self { state_dir, now, .. } = *self;
        let began = clock::begin();
        if jira.is_ok() {
            let testing = Testing::read(state_dir, conn, board);
            match Read::fetch(board, &Read::kept(conn), now, &testing) {
                Ok(data) => Read::keep(conn, &data),
                Err(fail) => {
                    self.failed_read(conn, &fail, began);
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/check.rs"]
mod tests;
