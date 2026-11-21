//! The Jira read of one check: your tickets and their family, kept, then the Jira moves of each point reached; and
//! the read when the tab opens.
use std::time::Instant;

use prw_core::jira::{Fail, Jira};
use prw_core::reach::says_network;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::table::Registry;
use prw_core::{clock, log};
use prw_errors::Report;
use prw_pr::check::JiraStep;
use prw_sessions::keys::Keys;
use serde_json::Value;

use crate::auto::Auto;
use crate::back::Back;
use crate::branches::Branches;
use crate::columns::Columns;
use crate::ended::Ended;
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
use crate::triage::Triage;
use crate::{flow, ticket};

const SOURCE: &str = "tickets";

/// The check's Jira read, at `now`, for `state_dir`'s Jira.
pub struct Check<'a> {
    pub state_dir: &'a StateDir,
    pub now: i64,
}

impl Check<'_> {
    fn failed_read(&self, conn: &mut Connection, fail: &Fail, began: Instant) -> JiraStep {
        let Self { state_dir, now } = *self;
        let mut data = Read::kept(conn);
        data["failedAt"] = Value::String(clock::stamp(now));
        data["refused"] = Value::Bool(matches!(fail, Fail::Refused(_)));
        Read::keep(conn, &data);
        // the network is a pause, not an error: the band says Jira did not answer, the next check reads again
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
            seconds: began.elapsed().as_secs_f64(),
        }
    }

    /// The Jira read of one check: your tickets and their family, kept; then the Jira moves of each point reached.
    #[allow(clippy::disallowed_methods)] // stray until app-root
    pub fn run(&self, reg: &Registry, conn: &mut Connection) -> JiraStep {
        let Self { state_dir, now } = *self;
        let began = Instant::now();
        let jira = match Jira::open(state_dir) {
            Ok(jira) => jira,
            Err(Fail::NoLogin(why)) => {
                return JiraStep::skipped(if why.starts_with("no Jira site") {
                    "not set up"
                } else {
                    "no Jira login: run `prw jira login`"
                })
            }
            Err(fail) => return self.failed_read(conn, &fail, began),
        };
        let testing = Testing::read(state_dir, conn, &jira);
        let data = match Read::fetch(&jira, &Read::kept(conn), now, &testing) {
            Ok(data) => data,
            Err(fail) => return self.failed_read(conn, &fail, began),
        };
        Read::keep(conn, &data);
        Columns::follow(state_dir, conn, &jira, &data, now);
        Keys { state_dir, conn }.renew(&data);
        prw_errors::Record::recovered(state_dir, SOURCE);
        let mut lines = Branches { state_dir }.look(conn, &data);
        lines.extend(MergedLines { state_dir, now }.follow(conn, &jira, &data));
        lines.extend(
            flow::Flow {
                state_dir,
                reg,
                now,
            }
            .follow(conn, &data),
        );
        lines.extend(Moves { state_dir }.follow(reg, conn, &jira, &data, now));
        lines.extend(Auto { state_dir }.follow(reg, conn, &data, now));
        lines.extend(Ended { state_dir }.follow(conn, &data, now));
        lines.extend(Parts::follow(state_dir, conn, &data));
        lines.extend(OnBase::follow(state_dir, conn));
        lines.extend(
            Back {
                state_dir,
                jira: &jira,
                data: &data,
            }
            .follow(conn),
        );
        lines.extend(Triage::follow(state_dir, conn, &jira, &data, now));
        lines.extend(ticket::finish_late(state_dir, reg, conn, now));
        lines.extend(Reread { state_dir, now }.run(reg, conn));
        lines.extend(
            Strays {
                state_dir,
                data: &data,
                now,
            }
            .end(conn),
        );
        lines.extend(
            NewComments {
                jira: &jira,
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
            seconds: began.elapsed().as_secs_f64(),
        }
    }

    /// The tab opened: Jira is read again when the kept read is older than one minute, the moves left to the next check.
    pub fn opened(&self, conn: &mut Connection) {
        let now = self.now;
        let kept = Read::kept(conn);
        let young = kept["at"]
            .as_str()
            .and_then(clock::parse)
            .is_some_and(|at| now - at < 60)
            && kept["failedAt"].is_null();
        if !young {
            self.read_now(conn);
        }
    }

    /// The round arrow's press: Jira is read again at once, the kept read's age no matter.
    #[allow(clippy::disallowed_methods)] // stray until app-root
    pub fn read_now(&self, conn: &mut Connection) {
        let Self { state_dir, now } = *self;
        let began = Instant::now();
        if let Ok(jira) = Jira::open(state_dir) {
            let testing = Testing::read(state_dir, conn, &jira);
            match Read::fetch(&jira, &Read::kept(conn), now, &testing) {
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
