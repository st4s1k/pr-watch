//! The time a session worked, logged on Jira subtasks by PR Watch itself (never by a session: the guard refuses the
//! word). It is the span of the session's Claude log minus every stretch over 15 minutes with no entry, so a night
//! waiting for Build it counts nothing. A plan, build, check or conflict session logs on its own ticket; a fix session
//! splits its time over the tickets of the PRs it pushed, else logs on its own. What was logged is kept, one note per
//! session and ticket, so time is posted once.
use serde_json::{json, Value};

use prw_core::jira::{Fail, Jira, Worklog, Wrote};
use prw_core::session::Kind;
use prw_core::store::Connection;
use prw_core::{keep, log};
use prw_errors::Report;
use prw_pr::engine::PR;
use prw_pr::picture::Picture;
use prw_usage::units::log_of;

use crate::record::{self, Record};

/// A stretch with no entry for longer than this is a wait, and counts nothing.
const WAIT: i64 = 15 * 60;
/// Less than this is not worth a worklog.
const LEAST: i64 = 60;
/// The note of what a session logged: `<session id>:<KEY>`.
const NOTE: &str = "worklog";
/// The kinds that log time, and the one that follows its pushes.
const LOGS: [Kind; 5] = [
    Kind::Plan,
    Kind::Build,
    Kind::Fix,
    Kind::Check,
    Kind::Conflict,
];

/// The time of the entries from `from` on.
#[derive(Debug, PartialEq, Eq)]
pub struct Stretch {
    pub seconds: i64,
    /// The first and the last entry counted.
    pub first: i64,
    pub last: i64,
}

/// The seconds between neighbouring entries at or after `from`, leaving out every gap longer than a wait. None when
/// no entry is at or after `from`; one entry alone is 0 seconds.
pub fn stretch(times: &[i64], from: i64) -> Option<Stretch> {
    let mut kept: Vec<i64> = times.iter().copied().filter(|at| *at >= from).collect();
    kept.sort_unstable();
    let (first, last) = (*kept.first()?, *kept.last()?);
    let seconds = kept
        .windows(2)
        .map(|pair| pair[1] - pair[0])
        .filter(|gap| *gap <= WAIT)
        .sum();
    Some(Stretch {
        seconds,
        first,
        last,
    })
}

/// The time of every entry of the session's Claude log.
fn times_of(session: &Record) -> Vec<i64> {
    if session.claude.is_empty() {
        return Vec::new();
    }
    let Some(text) = log_of(&session.claude).and_then(|path| std::fs::read_to_string(path).ok())
    else {
        return Vec::new();
    };
    text.lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter_map(|entry| crate::now::time(&entry["timestamp"]))
        .collect()
}

/// The tickets the session's time goes to: the PRs a fix session pushed (the notes `pushed` it owns) each name one;
/// else its own ticket. A kind that logs no time has none.
fn tickets_of(conn: &Connection, session: &Record) -> Vec<String> {
    if !LOGS.contains(&session.kind) {
        return Vec::new();
    }
    let mut keys: Vec<String> = Vec::new();
    if session.kind == Kind::Fix {
        for (pr, note) in keep::notes(conn, "pushed").unwrap_or_default() {
            let own =
                serde_json::from_str::<Value>(&note).is_ok_and(|note| note["own"] == session.id);
            let ticket = keep::picture(conn, PR, &pr)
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

/// What the session logged on its tickets before: the log time each mark reaches, by ticket.
fn marks(conn: &Connection, session: &Record) -> Vec<(String, i64)> {
    let under = format!("{}:", session.id);
    keep::notes_under(conn, NOTE, &under)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|(name, note)| {
            let upto = serde_json::from_str::<Value>(&note).ok()?["upto"].as_i64()?;
            Some((name[under.len()..].to_string(), upto))
        })
        .collect()
}

/// Where a ticket's time begins: its own mark, else the latest mark of the session's other tickets (a ticket that
/// joined later), else the session's start.
fn begins(marks: &[(String, i64)], session: &Record, key: &str) -> i64 {
    let own = marks
        .iter()
        .find(|(name, _)| name == key)
        .map(|(_, upto)| *upto);
    own.or_else(|| marks.iter().map(|(_, upto)| *upto).max())
        .unwrap_or(session.since)
}

fn source(session: &Record, key: &str) -> String {
    format!("jira-worklog:{}", note_key(session, key))
}

/// Logs `share` seconds on `key`, if it is a subtask: a ticket with no parent is a story, and gets none.
fn post(
    jira: &Jira,
    session: &Record,
    key: &str,
    (share, began): (i64, i64),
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
    // the post reads the worklogs first: time Jira has already (a mark that failed, a kill) is not posted again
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
) -> Result<(), String> {
    let before = keep::note_get(conn, NOTE, &note_key(session, key))
        .ok()
        .flatten()
        .and_then(|note| serde_json::from_str::<Value>(&note).ok())
        .and_then(|note| note["seconds"].as_i64())
        .unwrap_or(0);
    let note = json!({"seconds": before + share, "upto": last}).to_string();
    keep::note_put(conn, NOTE, &note_key(session, key), &note).map_err(|why| why.line)
}

/// Logs the time the session worked since its last mark, with `jira`, on its tickets (or on `only`, one of them, as
/// the move to Pending asks). A failure is one line in Errors and the mark stays, so the next try posts the time.
pub fn log_with(
    conn: &mut Connection,
    state_dir: &std::path::Path,
    jira: &Jira,
    session: &Record,
    only: Option<&str>,
) {
    let keys = tickets_of(conn, session);
    let times = times_of(session);
    let kept = marks(conn, session);
    let count = i64::try_from(keys.len()).unwrap_or(1);
    for key in keys
        .iter()
        .filter(|key| only.is_none_or(|one| one == key.as_str()))
    {
        let Some(stretch) = stretch(&times, begins(&kept, session, key)) else {
            continue;
        };
        let share = stretch.seconds / count;
        if share < LEAST {
            continue;
        }
        let (name, what) = (
            source(session, key),
            format!("{key}: its time in Jira failed"),
        );
        match post(jira, session, key, (share, stretch.first)) {
            Ok(logged) => {
                if logged {
                    log::action(&format!("{}: {share}s logged on {key}", session.id));
                    if let Err(why) = keep_mark(conn, session, key, share, stretch.last) {
                        log::action(&format!(
                            "{}: the mark of {key} was not kept ({why}); the next try reads Jira first",
                            session.id
                        ));
                    }
                }
                prw_errors::recovered(state_dir, &name);
            }
            Err(fail) => {
                let mut error = Report::new(&name, "error", &what);
                error.detail = Some(fail.to_string());
                error.fix_hint =
                    Some("It is tried again when the session ends or the ticket moves.".into());
                prw_errors::report(state_dir, &error);
            }
        }
    }
}

/// `log_with`, opening Jira: a session of an install with no Jira login logs nothing.
pub fn log(
    conn: &mut Connection,
    state_dir: &std::path::Path,
    session: &Record,
    only: Option<&str>,
) {
    if tickets_of(conn, session).is_empty() {
        return;
    }
    if let Ok(jira) = Jira::open(state_dir) {
        log_with(conn, state_dir, &jira, session, only);
    }
}

/// The live sessions that work on `key` log their time so far on it: before the move to Pending, whose time Jira asks for.
pub fn log_live(conn: &mut Connection, state_dir: &std::path::Path, jira: &Jira, key: &str) {
    for session in record::live(conn).unwrap_or_default() {
        if tickets_of(conn, &session).iter().any(|one| one == key) {
            log_with(conn, state_dir, jira, &session, Some(key));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const M: i64 = 60;

    #[test]
    fn a_wait_of_more_than_a_quarter_hour_is_cut() {
        // 10:00, 10:05, 10:30, 10:40: 5 + 10 minutes; the 25 minute gap is a wait
        let times = [0, 5 * M, 30 * M, 40 * M];
        let got = stretch(&times, 0).unwrap();
        assert_eq!((got.seconds, got.first, got.last), (15 * M, 0, 40 * M));
    }

    #[test]
    fn a_gap_of_exactly_a_quarter_hour_counts() {
        assert_eq!(stretch(&[0, 15 * M], 0).unwrap().seconds, 15 * M);
        assert_eq!(stretch(&[0, 15 * M + 1], 0).unwrap().seconds, 0);
    }

    #[test]
    fn one_entry_is_no_time_and_none_after_the_mark_is_nothing() {
        assert_eq!(stretch(&[100], 0).unwrap().seconds, 0);
        assert_eq!(stretch(&[100], 101), None);
        assert_eq!(stretch(&[], 0), None);
    }

    #[test]
    fn a_rerun_counts_from_the_mark_and_the_entries_come_in_any_order() {
        let got = stretch(&[40 * M, 0, 46 * M, 5 * M], 40 * M).unwrap();
        assert_eq!((got.seconds, got.first), (6 * M, 40 * M));
    }
}
