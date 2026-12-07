use crate::read::Read;
use crate::Error;
use prw_core::log;
use prw_errors::Report;
use prw_sessions::end::End;
use prw_sessions::record::Record;
use prw_store::keep;
use prw_store::store::Connection;
use prw_types::clock;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};
use std::path::Path;

use crate::auto::Auto;
use crate::question::Question;
use crate::step::Step;
use crate::testing::Testing;
use crate::ticket::Ticket;
use crate::ticketrun::TicketRun;
use crate::{prs::Pr, read};

const SESSION_STEPS: [Step; 4] = [Step::Read, Step::Plan, Step::Build, Step::Test];
const NOTE: &str = "session-ended";

pub struct Ended<'a> {
    pub state_dir: &'a StateDir,
}

fn source(key: &str) -> String {
    format!("session-ended:{key}")
}

impl Ended<'_> {
    fn over(&self, conn: &Connection, key: &str) -> bool {
        let data = Read::kept(conn);
        let Some(row) = read::all(&data).into_iter().find(|row| row["key"] == key) else {
            return true;
        };
        row["mine"] != true
            || read::done(row)
            || Testing::given(self.state_dir).delivered(row["status"].as_str().unwrap_or(""))
            || Pr::delivered(conn, key)
    }

    pub fn of(&self, conn: &Connection, key: &str) -> Option<Record> {
        let ticket = Ticket::of(conn, key);
        ticket.step().filter(|step| SESSION_STEPS.contains(step))?;
        if !ticket.sessions(conn).is_empty() || Question::asked(conn, key).is_some() {
            return None;
        }
        ticket
            .last_session(conn)
            .filter(|one| one.state == "ended" && !one.done_since(conn).unwrap_or(true))
            .filter(|_| !self.over(conn, key))
    }

    pub fn line(&self, conn: &Connection, key: &str) -> Option<Value> {
        self.of(conn, key).map(|_| {
            json!({"kind": "ended", "tone": "you", "text": "Its session ended",
            "title": "Its session ended with no Stop of yours. Resume goes on from its plan"})
        })
    }

    pub fn resume(
        &self,
        conn: &mut Connection,
        run: &TicketRun<'_>,
        key: &str,
    ) -> Result<String, Error> {
        let session = self
            .of(conn, key)
            .ok_or_else(|| Error::Refused(format!("{key} has no ended session to resume")))?;
        if let Some(line) = Ticket::of(conn, key).on_it(self.state_dir, conn, run.branches)? {
            return Err(Error::Refused(line));
        }
        Record::set_restarted(conn, &session.id, false)?;
        run.go_on(
            conn,
            &Ticket::of(conn, key),
            &session,
            session.go_on_words(),
        )?;
        Ok(format!("{key}: resumed, session {} goes on", session.id))
    }

    pub fn follow(
        &self,
        conn: &mut Connection,
        run: &TicketRun<'_>,
        data: &Value,
        now: i64,
    ) -> Vec<String> {
        let state_dir = self.state_dir;
        let _ = End::of(state_dir, run.sessions, run.programs, run.jira).reap(conn);
        let auto = Auto { state_dir };
        let mut lines = Vec::new();
        for key in read::all(data).iter().filter_map(|row| row["key"].as_str()) {
            let Some(session) = self.of(conn, key) else {
                if keep::Keep::on(conn)
                    .note_get(NOTE, key)
                    .ok()
                    .flatten()
                    .is_some()
                {
                    prw_errors::Record::recovered(state_dir, &source(key));
                    let _ = keep::Keep::on(conn).note_del(NOTE, key);
                }
                continue;
            };
            if session.restarted {
                lines.extend(self.second(conn, key));
            } else if auto.switch("auto_plan")
                && auto.working(now)
                && !Ticket::of(conn, key).is_parked()
            {
                lines.push(Self::again(conn, run, key, &session, now));
            }
        }
        lines
    }

    fn again(
        conn: &mut Connection,
        run: &TicketRun<'_>,
        key: &str,
        session: &Record,
        now: i64,
    ) -> String {
        let has = session.has_conversation(Path::new(&session.folder));
        let before = if has {
            Record::set_restarted(conn, &session.id, true).map_err(Error::from)
        } else {
            Ok(())
        };
        let went = before
            .and_then(|()| run.go_on(conn, &Ticket::of(conn, key), session, session.go_on_words()));
        let kept = if has {
            Ok(())
        } else {
            Record::set_restarted(conn, &session.id, true).map_err(Error::from)
        };
        let said = went.and(kept).map_or_else(
            |why| format!("{key}: its session ended; starting it again failed: {why}"),
            |()| {
                format!(
                    "{key}: its session ended; started again at {}",
                    clock::stamp(now)
                )
            },
        );
        log::action(&said);
        said
    }

    fn second(&self, conn: &mut Connection, key: &str) -> Option<String> {
        if keep::Keep::on(conn)
            .note_get(NOTE, key)
            .ok()
            .flatten()
            .is_some()
        {
            return None;
        }
        let what = format!("{key}: its session ended a second time");
        let mut error = Report::new(&source(key), "error", &what);
        error.detail =
            Some("PR Watch started it again once. Resume on its row goes on from its plan.".into());
        error.send(self.state_dir);
        let _ = keep::Keep::on(conn).note_put(NOTE, key, "1");
        log::action(&what);
        Some(what)
    }
}

#[cfg(test)]
#[path = "tests/ended.rs"]
mod tests;
