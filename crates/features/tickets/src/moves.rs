//! Jira moves, made by prw's own code, never by a session (the guard keeps Jira writes out of the sessions). Each point
//! of a ticket's work (points.rs) moves it to the Jira status Settings › Tickets › Jira moves maps it to: By itself, at
//! the next check, or Ask me, a question on the ticket's row that Move answers and Not now drops. A move is the
//! transition Jira offers whose target is that status, else the shortest path of transitions (path.rs); none is no
//! move, and the row says so: "Jira has no way from Pending to Ready to Test." Nothing leaves Jira's done category, and a
//! start moves only from To Do. What each point did is kept as the note `jira-move` `KEY:point`: "declined",
//! "done" (it moved, or was there) and "unreachable" are final, "asked" until the ticket passes it or QA's note changes it; a failed Jira call is "failed", one line in Errors,
//! and is tried again at the next check. A ticket whose status comment says "Can QA test it: No" goes to Closed when
//! its PR merges, never to Ready to Test; a ticket whose plan says `By hand:` goes to the hand row's status (Pending) instead, and is
//! your own task after that; that note is read again at each check, an asked move too. A ticket whose
//! status is at or past a point's target by the board's column order (columns.rs), or done, is neither asked nor moved,
//! and a question it had is taken back.
use prw_core::config::Settings;
use prw_core::jira::{Fail, Jira};
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::{clock, keep, log};
use prw_errors::Report;
use serde_json::{json, Value};

use crate::columns::Columns;
use crate::path::{self, Transitions};
use crate::points::{self, POINTS};
use crate::read;
use crate::storywait::Wait;

pub const NONE: &str = "—";
const KIND: &str = "jira-move";
const KEPT: i64 = clock::DAY;
const DEFAULT: [(&str, &str, &str); 5] = [
    ("start", "In Progress", "auto"),
    ("pr", "Pending", "auto"),
    ("merge", "Closed", "auto"),
    ("story", "Ready to Test", "ask"),
    ("hand", "Pending", "auto"),
];
const STUCK: &str = "Jira has no way";
const PAST: &str = "Nothing is left to move:";

/// The row of one point: its Jira status (none: no move) and How ("auto" or "ask").
pub type Row = (Option<String>, String);

/// The five rows of the config: each as saved, a missing or bad part its default (for a new install only).
pub fn rows(state_dir: &StateDir) -> Vec<(&'static str, Row)> {
    let block = Settings::of(state_dir).setting("tickets");
    let saved = &block["jira_moves"];
    POINTS
        .iter()
        .map(|point| {
            let (_, status, how) = DEFAULT
                .iter()
                .find(|(name, ..)| name == point)
                .copied()
                .unwrap_or_default();
            let one = &saved[*point];
            let said = one["status"]
                .as_str()
                .map(str::trim)
                .filter(|text| !text.is_empty())
                .unwrap_or(status);
            let how = one["how"]
                .as_str()
                .filter(|how| *how == "auto" || *how == "ask")
                .unwrap_or(how);
            let off = *point == "start" && block["in_progress_at_start"] == false && one.is_null();
            let status = (said != NONE && !off).then(|| said.to_string());
            (*point, (status, how.to_string()))
        })
        .collect()
}

pub(crate) fn lowered(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or(String::new(), |first| {
        first.to_lowercase().chain(chars).collect()
    })
}

/// {slot: record} as kept.
fn records(conn: &Connection) -> Vec<(String, Value)> {
    keep::notes(conn, KIND)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|(slot, text)| Some((slot, serde_json::from_str(&text).ok()?)))
        .collect()
}

fn record_of(conn: &Connection, key: &str, point: &str) -> Option<Value> {
    keep::note_get(conn, KIND, &format!("{key}:{point}"))
        .ok()
        .flatten()
        .and_then(|text| serde_json::from_str(&text).ok())
}

/// The record of `key`'s `point`; once the ticket moved ("done") the questions its other points still ask are taken
/// back ("declined"): a Move on them would send it backwards.
fn keep_record(
    conn: &mut Connection,
    now: i64,
    one: (&str, &str),
    status: &str,
    state: &str,
    said: &str,
    why: &str,
) {
    let (key, point) = one;
    if state == "done" {
        for (slot, mut other) in records(conn) {
            if other["key"] == key && other["state"] == "asked" {
                other["state"] = json!("declined");
                other["said"] = json!("");
                let _ = keep::note_put(conn, KIND, &slot, &other.to_string());
            }
        }
    }
    let record = json!({"key": key, "point": point, "status": status, "state": state, "said": said, "why": why, "at": now});
    let _ = keep::note_put(conn, KIND, &format!("{key}:{point}"), &record.to_string());
}

fn issue(key: &str) -> String {
    format!("/rest/api/3/issue/{key}")
}

fn transition<'a>(listed: &'a [Value], status: &str) -> Option<&'a Value> {
    listed
        .iter()
        .find(|one| path::plain(one["to"]["name"].as_str().unwrap_or("")) == path::plain(status))
}

/// The line the first PR's session leaves under For QA: nothing is written for QA yet. Read as an empty note, never as
/// "QA cannot test it". The skill `prw-pr-implement` names the same words.
pub const NOT_YET: &str = "No: not yet";

/// The row's words while the story has no QA note.
const EMPTY_NOTE: &str = "For QA is empty. Write the note, or does it need none?";

/// What the story's status comment says to QA.
enum Qa {
    Can,
    Cannot,
    /// No note: no status comment, no For QA under it, nothing under it, or only `NOT_YET`; the link to write it at.
    Empty(String),
}

/// The story's QA note: its "Can QA test it: Yes/No" line, "For QA: <text>", or the first line with text under a
/// "For QA" heading. Any "No: <why>" but `NOT_YET` is a note.
fn qa_read(jira: &Jira, story: &str) -> Result<Qa, Fail> {
    let page = format!("{}/browse/{story}", jira.site());
    for comment in prw_jira::Issue::of(jira, story).comments()? {
        let Some(text) = prw_jira::status_text(&comment) else {
            continue;
        };
        let lines: Vec<String> = text
            .lines()
            .map(|line| line.trim().to_lowercase())
            .filter(|line| !line.is_empty())
            .collect();
        let after = |line: &str, label: &str| {
            line.strip_prefix(label)
                .map(|rest| rest.trim_start_matches(':').trim().to_string())
        };
        let notes: Vec<String> = lines
            .iter()
            .enumerate()
            .filter_map(|(at, line)| {
                let said = after(line, "can qa test it").or_else(|| after(line, "for qa"))?;
                let said = if said.is_empty() {
                    lines.get(at + 1)?.clone()
                } else {
                    said
                };
                Some(said)
            })
            .collect();
        let id = comment["id"].as_str().unwrap_or("");
        let link = format!("{page}?focusedCommentId={id}");
        if notes.iter().all(|note| *note == NOT_YET.to_lowercase()) {
            return Ok(Qa::Empty(link));
        }
        return Ok(if notes.iter().any(|note| note.starts_with("no")) {
            Qa::Cannot
        } else {
            Qa::Can
        });
    }
    Ok(Qa::Empty(page))
}

/// What the QA note makes of a move's target: the target itself, `Closed` when QA cannot test it, or no move yet.
enum Note {
    Target(String),
    Empty(String),
}

impl Note {
    /// The target the note leaves, `status` when the note is empty.
    fn target(self, status: &str) -> String {
        match self {
            Note::Target(target) => target,
            Note::Empty(_) => status.to_string(),
        }
    }
}

/// Move ticket `key` to `status`: what it did, in the row's words ("Moved to X", "Already in X", "Nothing is left to
/// move: it is in Y, past X." for a ticket at or past `status` by `columns` or done, "Left in Y: not To Do" for a start, "Jira has no way from Y to X." and on a second line what Jira offers). Takes
/// the one transition to `status` when Jira offers it, else the shortest path.
fn to_status(
    jira: &Jira,
    key: &str,
    status: &str,
    (point, why): (&str, &str),
    columns: Option<&Columns>,
) -> Result<String, Fail> {
    let ticket = jira.get(&format!("{}?fields=status,issuetype,project", issue(key)))?;
    let fields = &ticket["fields"];
    let name = fields["status"]["name"]
        .as_str()
        .unwrap_or("its status")
        .to_string();
    let category = fields["status"]["statusCategory"]["key"]
        .as_str()
        .unwrap_or("");
    if path::plain(&name) == path::plain(status) {
        return Ok(format!("Already in {status}"));
    }
    if Columns::passed(columns, &name, category, status) {
        return Ok(format!("{PAST} it is in {name}, past {status}."));
    }
    if point == "start" && category != read::TODO {
        return Ok(format!("Left in {name}: not To Do"));
    }
    let moves = jira.get(&format!("{}/transitions", issue(key)))?;
    let offered: Vec<Value> = moves["transitions"].as_array().cloned().unwrap_or_default();
    if let Some(chosen) = transition(&offered, status) {
        send(jira, key, chosen)?;
        let moved = chosen["to"]["name"].as_str().unwrap_or(status);
        log::action(&format!(
            "{key}: moved to {moved} in Jira, {}",
            lowered(why)
        ));
        return Ok(format!("Moved to {moved}"));
    }
    let project = fields["project"]["key"].as_str().map_or_else(
        || key.rsplit_once('-').map_or("", |p| p.0).to_string(),
        String::from,
    );
    let kind = fields["issuetype"]["name"].as_str().unwrap_or("");
    let transitions = Transitions {
        jira,
        project: &project,
        kind,
    };
    if let Some(route) = transitions.shortest(&name, &offered, status)? {
        return walk(jira, key, (&name, offered), &route, (status, why));
    }
    let targets: Vec<&str> = offered
        .iter()
        .filter_map(|one| one["to"]["name"].as_str())
        .collect();
    let offers = if targets.is_empty() {
        format!("Jira offers no move from {name}.")
    } else {
        format!("Jira offers {} from {name}.", targets.join(", "))
    };
    Ok(format!("{STUCK} from {name} to {status}.\n{offers}"))
}

fn send(jira: &Jira, key: &str, chosen: &Value) -> Result<(), Fail> {
    prw_jira::Issue::of(jira, key).transition(chosen["id"].as_str().unwrap_or(""))
}

/// The transitions of `route` (status names, the target last), each step after the first read fresh from Jira; a step
/// it no longer offers is a failure, tried again at the next check from where the ticket is.
fn walk(
    jira: &Jira,
    key: &str,
    start: (&str, Vec<Value>),
    route: &[String],
    goal: (&str, &str),
) -> Result<String, Fail> {
    let (mut at, mut offered) = (start.0.to_string(), Some(start.1));
    for step in route {
        let listed = match offered.take() {
            Some(listed) => listed,
            None => jira.get(&format!("{}/transitions", issue(key)))?["transitions"]
                .as_array()
                .cloned()
                .unwrap_or_default(),
        };
        let chosen = transition(&listed, step).ok_or_else(|| Fail::Failed {
            status: None,
            line: format!("Jira no longer offers a move from {at} to {step}"),
        })?;
        send(jira, key, chosen)?;
        at = chosen["to"]["name"].as_str().unwrap_or(step).to_string();
        let way = if Some(step) != route.last() {
            format!("on its way to {}, ", goal.0)
        } else {
            String::new()
        };
        log::action(&format!(
            "{key}: moved to {at} in Jira, {way}{}",
            lowered(goal.1)
        ));
    }
    Ok(format!("Moved to {at}"))
}

fn final_state(said: &str) -> &'static str {
    if said.starts_with("Moved") || said.starts_with("Already") {
        "done"
    } else {
        "unreachable"
    }
}

fn source(key: &str, point: &str) -> String {
    format!("jira-move:{key}:{point}")
}

/// Move `key` to `status` for `point` now, and keep what came of it.
fn make(
    state_dir: &StateDir,
    conn: &mut Connection,
    jira: &Jira,
    now: i64,
    one: (&str, &str, &str),
    (status, columns): (&str, Option<&Columns>),
) -> Option<String> {
    let (key, point, words) = one;
    let what = format!("{key}: its move to {status} in Jira failed");
    if point == "pr" || point == "hand" {
        // Jira refuses Pending on a subtask with no time: log what the live sessions worked so far first
        prw_sessions::worked::Worked::of(state_dir).log_live(conn, jira, key);
    }
    match to_status(jira, key, status, (point, words), columns) {
        Ok(said) => {
            prw_errors::Record::recovered(state_dir, &source(key, point));
            if said.starts_with(PAST) {
                keep_record(conn, now, (key, point), status, "declined", "", words);
                return None;
            }
            keep_record(
                conn,
                now,
                (key, point),
                status,
                final_state(&said),
                &said,
                words,
            );
            Some(format!("{key}: {}", said.lines().next().unwrap_or("")))
        }
        Err(fail) => {
            let mut error = Report::new(&source(key, point), "error", &what);
            error.detail = Some(fail.to_string());
            error.fix_hint = Some("It is tried again at the next check.".into());
            error.send(state_dir);
            let said = format!(
                "Move to {status} failed: {}; tried again at the next check",
                fail.to_string().chars().take(200).collect::<String>()
            );
            keep_record(conn, now, (key, point), status, "failed", &said, words);
            Some(format!("{key}: {what}"))
        }
    }
}

/// The status and category the kept read gives `key`.
fn standing(read: &Value, key: &str) -> (String, String) {
    let text = |row: &Value, field: &str| row[field].as_str().unwrap_or("").to_string();
    read::all(read)
        .into_iter()
        .find(|row| row["key"] == key)
        .map(|row| (text(row, "status"), text(row, "category")))
        .unwrap_or_default()
}

/// A question on a ticket that is done is taken back: nothing is left to move.
fn withdraw_done(conn: &mut Connection, read: &Value) {
    let done: Vec<&str> = read::all(read)
        .into_iter()
        .filter(|row| read::done(row))
        .filter_map(|row| row["key"].as_str())
        .collect();
    for (slot, mut record) in records(conn) {
        if record["state"] == "asked" && done.iter().any(|key| record["key"] == *key) {
            record["state"] = json!("declined");
            record["said"] = json!("");
            let _ = keep::note_put(conn, KIND, &slot, &record.to_string());
        }
    }
}

/// A "Jira has no way" line is read again like an open question: once its ticket is done, or at or past the move's
/// target by the board's column order, the line is taken back. Before the target, on no column, with no board or with
/// a failed column read, it stays.
fn withdraw_unreachable(
    state_dir: &StateDir,
    conn: &mut Connection,
    jira: &Jira,
    read: &Value,
    now: i64,
) {
    for (_, record) in records(conn) {
        let text = |field: &str| record[field].as_str().unwrap_or("").to_string();
        if text("state") != "unreachable" {
            continue;
        }
        let (key, point, target) = (text("key"), text("point"), text("status"));
        let (at, category) = standing(read, &key);
        let columns = Columns::for_key(state_dir, conn, jira, read, &key, now);
        if Columns::passed(columns.as_ref(), &at, &category, &target) {
            keep_record(
                conn,
                now,
                (&key, &point),
                &target,
                "declined",
                "",
                &text("why"),
            );
        }
    }
}

/// After each check: each point reached and not handled yet moves its ticket, or is asked on its row, as Settings says;
/// with Fully automatic on, every row that has a move moves it, an asked one too.
/// A ticket at or past the target by the board's column order, or done, gets neither, and its open question goes. The
/// QA note is read again for each merge and story point, an asked one too: when QA cannot test it, the question is asked
/// again for Closed. A story move (or a lone ticket's) at its last merge waits first, before the note is read, while a
/// merged ticket of it still finishes or main's run of the last merge commit goes or is red (storywait.rs); the row says
/// which. A failed Jira call goes to Errors and is tried again at the next check. The lines say what was done.
pub fn follow(
    state_dir: &StateDir,
    conn: &mut Connection,
    jira: &Jira,
    read: &Value,
    now: i64,
) -> Vec<String> {
    let wanted = rows(state_dir);
    // Fully automatic: a row that says "ask" moves by itself
    let full = crate::autofix::AutoFix { state_dir }.top();
    let theirs = points::foreign(read);
    let story_of = |key: &str| {
        read::all(read)
            .into_iter()
            .find(|row| row["key"] == key)
            .and_then(|row| prw_core::claimed::story_in(row).map(String::from))
    };
    // nothing for a story that is not yours or its subtasks: a Jira write cannot be taken back
    let reached: Vec<_> = points::found(state_dir, conn, read)
        .into_iter()
        .filter(|(key, ..)| {
            !theirs.contains(key) && !theirs.contains(&story_of(key).unwrap_or_default())
        })
        .collect();
    forget_failures(state_dir, conn, &reached, &wanted);
    withdraw_done(conn, read);
    withdraw_unreachable(state_dir, conn, jira, read, now);
    let mut lines = Vec::new();
    for (key, point, words) in &reached {
        let Some((_, (status, how))) = wanted.iter().find(|(name, _)| name == point) else {
            continue;
        };
        let before = record_of(conn, key, point);
        let state = before.as_ref().and_then(|one| one["state"].as_str());
        let asked = state == Some("asked");
        if state.is_some_and(|state| !matches!(state, "failed" | "asked" | "waits")) {
            continue;
        }
        let Some(mut status) = status.clone() else {
            if *point == "merge" && !asked {
                keep_record(conn, now, (key, point), "", "none", "", words);
            }
            continue;
        };
        let (at, category) = standing(read, key);
        let columns = Columns::for_key(state_dir, conn, jira, read, key, now);
        let passed = |status: &str| Columns::passed(columns.as_ref(), &at, &category, status);
        let waiting = if *point == "story" {
            Wait::of(state_dir, conn, read, key, now)
        } else {
            None
        };
        let noted = |status: &str| {
            if *point == "merge" || *point == "story" {
                match qa_read(jira, &story_of(key).unwrap_or_else(|| key.clone())) {
                    Ok(Qa::Cannot) => Ok(Note::Target("Closed".to_string())),
                    Ok(Qa::Empty(link)) if *point == "story" => Ok(Note::Empty(link)),
                    Ok(_) => Ok(Note::Target(status.to_string())),
                    Err(fail) => Err(format!("{key}: its status comment was not read: {fail}")),
                }
            } else {
                Ok(Note::Target(status.to_string()))
            }
        };
        if let Some(wait) = &waiting {
            // the note can still turn the target into Closed, so a story at the target waits too
            let target = if passed(&status) {
                noted(&status).map(|note| note.target(&status))
            } else {
                Ok(status.clone())
            };
            match target {
                Ok(target) if passed(&target) => {}
                Ok(_) => {
                    let held = Held {
                        key,
                        point,
                        status: &status,
                        why: words,
                        now,
                    };
                    lines.extend(held.keep(state_dir, conn, wait, before.as_ref()));
                    continue;
                }
                Err(line) => {
                    lines.push(line);
                    continue;
                }
            }
        }
        if state == Some("waits") {
            // the wait is over: its row words go before anything else is read
            prw_errors::Record::recovered(state_dir, &source(key, point));
            let _ = keep::note_del(conn, KIND, &format!("{key}:{point}"));
        }
        let mut empty = None;
        match noted(&status) {
            Ok(Note::Target(target)) => status = target,
            Ok(Note::Empty(link)) => empty = Some(link),
            Err(line) => {
                lines.push(line);
                continue;
            }
        }
        if passed(&status) {
            prw_errors::Record::recovered(state_dir, &source(key, point));
            keep_record(conn, now, (key, point), &status, "declined", "", words);
        } else if let Some(link) = empty {
            // no QA note: nothing moves, Fully automatic too, until the note is written or "It needs none" is pressed
            let same = before
                .as_ref()
                .is_some_and(|one| one["note"] == true && one["status"] == status.as_str());
            if !same {
                let record = json!({"key": key, "point": point, "status": status, "state": "asked", "note": true,
                    "said": EMPTY_NOTE, "url": link, "why": words, "at": now});
                let _ = keep::note_put(conn, KIND, &format!("{key}:{point}"), &record.to_string());
                lines.push(format!("{key}: asks for its QA note"));
            }
        } else if asked
            && !full
            && before
                .as_ref()
                .is_some_and(|one| one["note"] != true && one["status"] == status.as_str())
        {
            // the question stands as it is
        } else if how == "ask" && !full {
            let said = format!("{}. Move it to {status}?", lowered(words));
            keep_record(conn, now, (key, point), &status, "asked", &said, words);
            lines.push(format!("{key}: asks to move to {status}"));
        } else {
            let made = make(
                state_dir,
                conn,
                jira,
                now,
                (key, point, words),
                (&status, columns.as_ref()),
            );
            lines.extend(made);
        }
    }
    lines
}

/// A story move that waits: its row, and the words of what it waits for.
struct Held<'a> {
    key: &'a str,
    point: &'a str,
    status: &'a str,
    why: &'a str,
    now: i64,
}

impl Held<'_> {
    /// Keep that the move waits for `wait`, the row's words and link; one line when the words are new. An unread run is
    /// one line in Errors, tried again at the next check; the other waits clear it.
    fn keep(
        &self,
        state_dir: &StateDir,
        conn: &mut Connection,
        wait: &Wait,
        before: Option<&Value>,
    ) -> Option<String> {
        let Held {
            key,
            point,
            status,
            why,
            now,
        } = *self;
        let (said, url) = wait.said();
        if let Wait::Unread(fail) = wait {
            let what = format!("{key}: main's run of its last merge was not read");
            let mut error = Report::new(&source(key, point), "error", &what);
            error.detail = Some(fail.clone());
            error.fix_hint = Some("It is tried again at the next check.".into());
            error.send(state_dir);
        } else {
            prw_errors::Record::recovered(state_dir, &source(key, point));
        }
        let new = before.is_none_or(|one| one["said"] != said.as_str());
        let record = json!({"key": key, "point": point, "status": status, "state": "waits", "said": said, "url": url, "why": why, "at": now});
        let _ = keep::note_put(conn, KIND, &format!("{key}:{point}"), &record.to_string());
        new.then(|| format!("{key}: {}", lowered(&said)))
    }
}

/// A failed move that is not tried again (its point is no longer reached, or its row names another status or no move)
/// goes from Errors and from the notes.
fn forget_failures(
    state_dir: &StateDir,
    conn: &mut Connection,
    reached: &[(String, &'static str, String)],
    wanted: &[(&str, Row)],
) {
    for (slot, record) in records(conn) {
        let (key, point) = (
            record["key"].as_str().unwrap_or(""),
            record["point"].as_str().unwrap_or(""),
        );
        let still = reached.iter().any(|(k, p, _)| k == key && *p == point)
            && wanted.iter().any(|(p, (status, _))| {
                *p == point && status.as_deref() == record["status"].as_str()
            });
        if matches!(record["state"].as_str(), Some("failed" | "waits")) && !still {
            prw_errors::Record::recovered(state_dir, &source(key, point));
            let _ = keep::note_del(conn, KIND, &slot);
        }
    }
}

/// Move (`yes`) or Not now on the question of `key`'s row: (ok, message when not). Move makes the move at once; a failed
/// call answers not ok and the question stays.
pub fn answer(
    state_dir: &StateDir,
    conn: &mut Connection,
    key: &str,
    point: &str,
    yes: bool,
) -> (bool, String) {
    let Some(record) = record_of(conn, key, point).filter(|one| one["state"] == "asked") else {
        return (false, "There is nothing to move.".into());
    };
    let (now, status, why) = (
        clock::now(),
        record["status"].as_str().unwrap_or("").to_string(),
        record["why"].as_str().unwrap_or("").to_string(),
    );
    if !yes {
        keep_record(conn, now, (key, point), &status, "declined", "", &why);
        return (true, String::new());
    }
    let jira = match Jira::open(state_dir) {
        Ok(jira) => jira,
        Err(fail) => return (false, fail.to_string()),
    };
    let read = read::kept(conn);
    let columns = Columns::for_key(state_dir, conn, &jira, &read, key, now);
    match to_status(&jira, key, &status, (point, &why), columns.as_ref()) {
        Ok(said) if said.starts_with(PAST) => {
            keep_record(conn, now, (key, point), &status, "declined", "", &why);
            (true, said)
        }
        Ok(said) => {
            keep_record(
                conn,
                now,
                (key, point),
                &status,
                final_state(&said),
                &said,
                &why,
            );
            (true, String::new())
        }
        Err(fail) => (
            false,
            format!(
                "Move to {status} failed: {}",
                fail.to_string().chars().take(200).collect::<String>()
            ),
        ),
    }
}

/// {key: {"text", "hover", "ask": {"point"} or null, "failed", "stuck"}}: what each ticket's row says of its Jira moves:
/// the question it waits on (the newest), else the words of the newest move of the last day.
pub fn said(conn: &Connection, now: i64) -> serde_json::Map<String, Value> {
    let mut all = records(conn);
    all.sort_by_key(|(_, record)| record["at"].as_i64().unwrap_or(0));
    let mut found = serde_json::Map::new();
    for (_, record) in all {
        let asked = record["state"] == "asked";
        let words = record["said"].as_str().unwrap_or("");
        let seen = now - record["at"].as_i64().unwrap_or(0);
        if !asked && (words.is_empty() || record["state"] == "declined" || seen > KEPT) {
            continue;
        }
        let key = record["key"].as_str().unwrap_or("").to_string();
        if asked || found.get(&key).is_none_or(|one| one["ask"].is_null()) {
            let (text, hover) = words.split_once('\n').unwrap_or((words, ""));
            found.insert(
                key,
                json!({"text": text, "hover": hover, "ask": if asked { json!({"point": record["point"], "note": record["note"] == true}) } else { Value::Null },
                    "failed": text.starts_with("Move to"), "waits": record["state"] == "waits",
                    "href": record["url"].as_str().filter(|url| !url.is_empty()), "stuck": text.starts_with(STUCK)}),
            );
        }
    }
    found
}
