use crate::Error;
use serde_json::{json, Value};

use prw_core::jira::{Fail, Worklog, Wrote};
use prw_core::jirarest::JiraRest;
use prw_core::session::Kind;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::{keep, log};
use prw_errors::Report;
use prw_pr::engine::PR;
use prw_pr::picture::Picture;
use prw_usage::units::log_of;

use crate::now::Transcript;
use crate::record::Record;
use crate::stretch::Stretch;

const LEAST: i64 = 60;
const NOTE: &str = "worklog";
const LOGS: [Kind; 6] = [
    Kind::Plan,
    Kind::Build,
    Kind::Local,
    Kind::Fix,
    Kind::Check,
    Kind::Conflict,
];

pub struct Worked<'a> {
    state_dir: &'a StateDir,
}

impl<'a> Worked<'a> {
    pub fn of(state_dir: &'a StateDir) -> Self {
        Self { state_dir }
    }

    fn times_of(session: &Record) -> Vec<i64> {
        if session.claude.is_empty() {
            return Vec::new();
        }
        let Some(text) =
            log_of(&session.claude).and_then(|path| std::fs::read_to_string(path).ok())
        else {
            return Vec::new();
        };
        text.lines()
            .filter_map(|line| serde_json::from_str::<Value>(line).ok())
            .filter_map(|entry| Transcript::time(&entry["timestamp"]))
            .collect()
    }

    fn tickets_of(conn: &Connection, session: &Record) -> Vec<String> {
        if !LOGS.contains(&session.kind) {
            return Vec::new();
        }
        let mut keys: Vec<String> = Vec::new();
        if session.kind == Kind::Fix {
            for (pr, note) in keep::Keep::on(conn).notes("pushed").unwrap_or_default() {
                let own = serde_json::from_str::<Value>(&note)
                    .is_ok_and(|note| note["own"] == session.id);
                let ticket = keep::Keep::on(conn)
                    .picture(PR, &pr)
                    .ok()
                    .flatten()
                    .and_then(|facts| serde_json::from_str::<Picture>(&facts).ok())
                    .map(|picture| picture.ticket)
                    .unwrap_or_default();
                if own && !ticket.is_empty() && !keys.contains(&ticket) {
                    keys.push(ticket);
                }
            }
        }
        if keys.is_empty() && !session.key.is_empty() {
            keys.push(session.key.clone());
        }
        keys
    }

    fn note_key(session: &Record, key: &str) -> String {
        format!("{}:{key}", session.id)
    }

    fn marks(conn: &Connection, session: &Record) -> Vec<(String, i64)> {
        let under = format!("{}:", session.id);
        keep::Keep::on(conn)
            .notes_under(NOTE, &under)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|(name, note)| {
                let upto = serde_json::from_str::<Value>(&note).ok()?["upto"].as_i64()?;
                Some((name[under.len()..].to_string(), upto))
            })
            .collect()
    }

    fn begins(marks: &[(String, i64)], session: &Record, key: &str) -> i64 {
        let own = marks
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, upto)| *upto);
        own.or_else(|| marks.iter().map(|(_, upto)| *upto).max())
            .unwrap_or(session.since)
    }

    fn source(session: &Record, key: &str) -> String {
        format!("jira-worklog:{}", Self::note_key(session, key))
    }

    fn post(
        jira: &dyn JiraRest,
        session: &Record,
        key: &str,
        share: i64,
        began: i64,
    ) -> Result<bool, Fail> {
        let read = jira.get(&format!("/rest/api/3/issue/{key}?fields=parent"))?;
        if read["fields"]["parent"].is_null() {
            log::action(&format!(
                "{}: no time logged on {key}: it is a story",
                session.id
            ));
            return Ok(false);
        }
        let comment = format!("Worked by {} ({})", session.id, session.kind);
        let work = Worklog {
            seconds: share,
            began,
            comment: &comment,
        };
        if let Wrote::AlreadyThere(id) = jira.log_work(key, &work)? {
            log::action(&format!(
                "{}: the {share}s on {key} are in Jira already (worklog {id})",
                session.id
            ));
        }
        Ok(true)
    }

    fn keep_mark(
        conn: &mut Connection,
        session: &Record,
        key: &str,
        share: i64,
        last: i64,
    ) -> Result<(), Error> {
        let before = keep::Keep::on(conn)
            .note_get(NOTE, &Self::note_key(session, key))
            .ok()
            .flatten()
            .and_then(|note| serde_json::from_str::<Value>(&note).ok())
            .and_then(|note| note["seconds"].as_i64())
            .unwrap_or(0);
        let note = json!({"seconds": before + share, "upto": last}).to_string();
        keep::Keep::on(conn)
            .note_put(NOTE, &Self::note_key(session, key), &note)
            .map_err(Error::from)
    }

    pub fn log_with(
        &self,
        conn: &mut Connection,
        jira: &dyn JiraRest,
        session: &Record,
        only: Option<&str>,
    ) {
        let keys = Self::tickets_of(conn, session);
        let times = Self::times_of(session);
        let kept = Self::marks(conn, session);
        let count = i64::try_from(keys.len()).unwrap_or(1);
        for key in keys
            .iter()
            .filter(|key| only.is_none_or(|one| one == key.as_str()))
        {
            let Some(stretch) = Stretch::of(&times, Self::begins(&kept, session, key)) else {
                continue;
            };
            let share = stretch.seconds / count;
            if share < LEAST {
                continue;
            }
            let (name, what) = (
                Self::source(session, key),
                format!("{key}: its time in Jira failed"),
            );
            match Self::post(jira, session, key, share, stretch.first) {
                Ok(logged) => {
                    if logged {
                        log::action(&format!("{}: {share}s logged on {key}", session.id));
                        if let Err(why) = Self::keep_mark(conn, session, key, share, stretch.last) {
                            log::action(&format!(
                                "{}: the mark of {key} was not kept ({why}); the next try reads Jira first",
                                session.id
                            ));
                        }
                    }
                    prw_errors::Record::recovered(self.state_dir, &name);
                }
                Err(fail) => {
                    let mut error = Report::new(&name, "error", &what);
                    error.detail = Some(fail.to_string());
                    error.fix_hint =
                        Some("It is tried again when the session ends or the ticket moves.".into());
                    error.send(self.state_dir);
                }
            }
        }
    }

    pub fn log(
        &self,
        conn: &mut Connection,
        jira: Option<&dyn JiraRest>,
        session: &Record,
        only: Option<&str>,
    ) {
        if Self::tickets_of(conn, session).is_empty() {
            return;
        }
        if let Some(jira) = jira {
            self.log_with(conn, jira, session, only);
        }
    }

    pub fn log_live(&self, conn: &mut Connection, jira: &dyn JiraRest, key: &str) {
        for session in Record::live(conn).unwrap_or_default() {
            if Self::tickets_of(conn, &session)
                .iter()
                .any(|one| one == key)
            {
                self.log_with(conn, jira, &session, Some(key));
            }
        }
    }
}
