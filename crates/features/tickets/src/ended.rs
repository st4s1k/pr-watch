//! A ticket whose session ended with no Stop of yours (dev/specs/ticket-states.md, side state Ended, which only states 4
//! to 10 have): its step is still reading, planning, building or testing, no plan or build session of PR Watch's runs on
//! it and its owner reported no done. A ticket Jira shows in testing (T4) or Done, one that is not yours, and one whose
//! PR merged have none: the work is delivered or left. With Plan by itself on the check starts it again once (`claude --resume`, the same conversation; anew with its brief when it wrote none); the end
//! word of the session's hook starts it again too, and either one spends the single start. After a second end the row
//! says "Its session ended", goes amber with Resume, and one record in Errors names the ticket; Resume takes the
//! conversation up again and gives it its one start again. The record clears once a session runs. A ticket whose
//! question is open has no Ended: it asks you (side state Asks you, no Errors record), whoever ended its session.

use crate::read::Read;
use crate::Error;
use prw_core::keep;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::{clock, log};
use prw_errors::Report;
use prw_sessions::end::End;
use prw_sessions::record::Record;
use serde_json::{json, Value};
use std::path::Path;

use crate::auto::Auto;
use crate::question::Question;
use crate::step::Step;
use crate::testing::Testing;
use crate::ticket::Ticket;
use crate::{prs::Pr, read};

/// The steps whose session has work to do: its end leaves the ticket with nobody on it.
const SESSION_STEPS: [Step; 4] = [Step::Read, Step::Plan, Step::Build, Step::Test];
/// The note of the tickets whose record in Errors is open.
const NOTE: &str = "session-ended";

/// The sessions of tickets that ended with no Stop of yours, in `state_dir`.
pub struct Ended<'a> {
    pub state_dir: &'a StateDir,
}

/// The source of the record in Errors that names `key`.
fn source(key: &str) -> String {
    format!("session-ended:{key}")
}

impl Ended<'_> {
    /// True when Jira shows `key` in a testing status (T4), a deployed or verified one, or Done, it is not yours, or a PR of
    /// it merged: states 11 to 13 and the delivery, where no session is owed. A merged PR is known only while its picture
    /// is kept: one that merged before the store began has none, so the status carries it (PRJ-1934, Verified on Dev).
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

    /// The session of `key` that ended and left it with nobody on it, none while one runs, the step moved on, its owner
    /// reported its done, the ticket is over (`over`) or its question is open: that ticket asks you, and your answer takes
    /// the conversation up again (`Ticket::tell`).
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

    /// The row's words for the ticket, none when its session did not end: amber, with the button Resume (button.rs).
    pub fn line(&self, conn: &Connection, key: &str) -> Option<Value> {
        self.of(conn, key).map(|_| {
            json!({"kind": "ended", "tone": "you", "text": "Its session ended",
            "title": "Its session ended with no Stop of yours. Resume goes on from its plan"})
        })
    }

    /// Resume on a ticket whose session ended: the same conversation goes on, and a later end is started again once.
    pub fn resume(&self, conn: &mut Connection, key: &str) -> Result<String, Error> {
        let session = self
            .of(conn, key)
            .ok_or_else(|| Error::Refused(format!("{key} has no ended session to resume")))?;
        if let Some(line) = Ticket::of(conn, key).on_it(self.state_dir, conn)? {
            return Err(Error::Refused(line));
        }
        Record::set_restarted(conn, &session.id, false)?;
        Ticket::of(conn, key).go_on(self.state_dir, conn, &session, session.go_on_words())?;
        Ok(format!("{key}: resumed, session {} goes on", session.id))
    }

    /// The check's turn: an ended session not yet started again is, once, while Plan is on and the hours allow; one that
    /// ended a second time gets its one record in Errors; a record whose session runs again, or whose ticket moved on,
    /// clears.
    pub fn follow(&self, conn: &mut Connection, data: &Value, now: i64) -> Vec<String> {
        let state_dir = self.state_dir;
        let _ = End::of(state_dir).reap(conn);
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
            // a step parked for your call (the watch closed its stuck session) is not started again by itself
            && !Ticket::of(conn, key).is_parked()
            {
                lines.push(self.again(conn, key, &session, now));
            }
        }
        lines
    }

    fn again(&self, conn: &mut Connection, key: &str, session: &Record, now: i64) -> String {
        // the flag is set before a start that goes on in its conversation, so a session that ends at once counts the
        // restart; a fresh start's claim clears it, so there it is set after the claim
        let has = session.has_conversation(Path::new(&session.folder));
        let before = if has {
            Record::set_restarted(conn, &session.id, true).map_err(Error::from)
        } else {
            Ok(())
        };
        let went = before.and_then(|()| {
            Ticket::of(conn, key).go_on(self.state_dir, conn, session, session.go_on_words())
        });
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
