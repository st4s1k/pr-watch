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
//! and a question it had is taken back. A "done" record lasts until the fix after a reopen goes on: its session
//! starting forgets the start's (`restarted`), its PR opening forgets the others (`reopened`), so the merge moves the
//! ticket again.
use prw_core::config::Settings;
use prw_core::jira::{Fail, Jira};
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::{clock, keep, log};
use prw_errors::Report;
use serde_json::{json, Value};

use crate::columns::Columns;
use crate::path::{self, Transitions};
use crate::points::{self, Points, Story, POINTS};
use crate::prs::Pr;
use crate::read;
use crate::read::Read;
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
const REOPENED: &str = "Reopened";
const STUCK: &str = "Jira has no way";
const PAST: &str = "Nothing is left to move:";

/// The row of one point: its Jira status (none: no move) and How ("auto" or "ask").
pub type Row = (Option<String>, String);

pub(crate) fn lowered(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or(String::new(), |first| {
        first.to_lowercase().chain(chars).collect()
    })
}

fn issue(key: &str) -> String {
    format!("/rest/api/3/issue/{key}")
}

fn transition<'a>(listed: &'a [Value], status: &str) -> Option<&'a Value> {
    listed
        .iter()
        .find(|one| path::plain(one["to"]["name"].as_str().unwrap_or("")) == path::plain(status))
}

pub use prw_jira::NOT_YET;

/// The row's words while the story has no QA note.
const EMPTY_NOTE: &str = "For QA is empty. Write the note, or does it need none?";

/// What the story's status comment says to QA.
enum Qa {
    Can,
    Cannot,
    /// No note: no status comment, no For QA under it, nothing under it, or only `NOT_YET`; the link to write it at.
    Empty(String),
}

impl Qa {
    /// The story's QA note: its "Can QA test it: Yes/No" line, "For QA: <text>", or the first line with text under a
    /// "For QA" heading. Any "No: <why>" but `NOT_YET` is a note.
    fn read(jira: &Jira, story: &str) -> Result<Qa, Fail> {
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

/// Moves a ticket in Jira.
struct Mover<'a> {
    jira: &'a Jira,
}

impl Mover<'_> {
    /// Move ticket `key` to `status`: what it did, in the row's words ("Moved to X", "Already in X", "Nothing is left to
    /// move: it is in Y, past X." for a ticket at or past `status` by `columns` or done, "Left in Y: not To Do" for a start, "Jira has no way from Y to X." and on a second line what Jira offers). Takes
    /// the one transition to `status` when Jira offers it, else the shortest path.
    fn to_status(
        &self,
        slot: Slot,
        status: &str,
        why: &str,
        columns: Option<&Columns>,
    ) -> Result<String, Fail> {
        let Slot { key, point } = slot;
        let jira = self.jira;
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
        self.go(slot, &name, fields, status, why)
    }

    /// The tail of a move: the transition Jira offers to `status` from `name`, else the shortest path, else the
    /// row's STUCK words. `fields` are the ticket's `status,issuetype,project` fields.
    fn go(
        &self,
        slot: Slot,
        name: &str,
        fields: &Value,
        status: &str,
        why: &str,
    ) -> Result<String, Fail> {
        let (jira, key) = (self.jira, slot.key);
        let moves = jira.get(&format!("{}/transitions", issue(key)))?;
        let offered: Vec<Value> = moves["transitions"].as_array().cloned().unwrap_or_default();
        if let Some(chosen) = transition(&offered, status) {
            self.send(key, chosen)?;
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
        if let Some(route) = transitions.shortest(name, &offered, status)? {
            return self.walk(slot, name, offered, &route, status, why);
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

    /// Reopen ticket `key` on your ask: from Jira's done category to Reopened, by the shortest path. No record is
    /// kept: a Reopened you ask for is no Jira move point.
    fn reopen(&self, key: &str) -> Result<String, Fail> {
        let ticket = self
            .jira
            .get(&format!("{}?fields=status,issuetype,project", issue(key)))?;
        let fields = &ticket["fields"];
        let name = fields["status"]["name"].as_str().unwrap_or("its status");
        let category = fields["status"]["statusCategory"]["key"]
            .as_str()
            .unwrap_or("");
        if path::plain(name) == path::plain(REOPENED) {
            return Ok(format!("Already in {REOPENED}"));
        }
        if category != read::DONE {
            return Ok(format!("{key} is not done in Jira: it is in {name}"));
        }
        self.go(
            Slot {
                key,
                point: "reopen",
            },
            name,
            fields,
            REOPENED,
            "you asked for it",
        )
    }

    fn send(&self, key: &str, chosen: &Value) -> Result<(), Fail> {
        prw_jira::Issue::of(self.jira, key).transition(chosen["id"].as_str().unwrap_or(""))
    }

    /// The transitions of `route` (status names, the target last), each step after the first read fresh from Jira; a step
    /// it no longer offers is a failure, tried again at the next check from where the ticket is.
    fn walk(
        &self,
        slot: Slot,
        from: &str,
        offers: Vec<Value>,
        route: &[String],
        status: &str,
        why: &str,
    ) -> Result<String, Fail> {
        let key = slot.key;
        let (mut at, mut offered) = (from.to_string(), Some(offers));
        for step in route {
            let listed = match offered.take() {
                Some(listed) => listed,
                None => self.jira.get(&format!("{}/transitions", issue(key)))?["transitions"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default(),
            };
            let chosen = transition(&listed, step).ok_or_else(|| Fail::Failed {
                status: None,
                line: format!("Jira no longer offers a move from {at} to {step}"),
            })?;
            self.send(key, chosen)?;
            at = chosen["to"]["name"].as_str().unwrap_or(step).to_string();
            let way = if Some(step) != route.last() {
                format!("on its way to {}, ", status)
            } else {
                String::new()
            };
            log::action(&format!(
                "{key}: moved to {at} in Jira, {way}{}",
                lowered(why)
            ));
        }
        Ok(format!("Moved to {at}"))
    }
}

fn final_state(said: &str) -> &'static str {
    if said.starts_with("Moved") || said.starts_with("Already") {
        "done"
    } else {
        "unreachable"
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

/// The Jira moves of a state folder's tickets: the rows of Settings, the questions they ask, the moves they make.
pub struct Moves<'a> {
    pub state_dir: &'a StateDir,
}

/// A ticket's point: the name of its kept record.
#[derive(Clone, Copy)]
struct Slot<'a> {
    key: &'a str,
    point: &'a str,
}

impl Slot<'_> {
    fn id(&self) -> String {
        format!("{}:{}", self.key, self.point)
    }

    fn source(&self) -> String {
        format!("jira-move:{}", self.id())
    }
}

/// A move that is due: its point, target, the row's words and the time.
#[derive(Clone, Copy)]
struct Due<'a> {
    slot: Slot<'a>,
    status: &'a str,
    why: &'a str,
    now: i64,
}

impl Moves<'_> {
    /// The five rows of the config: each as saved, a missing or bad part its default (for a new install only).
    pub fn rows(&self) -> Vec<(&'static str, Row)> {
        let block = Settings::of(self.state_dir).setting("tickets");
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
                let off =
                    *point == "start" && block["in_progress_at_start"] == false && one.is_null();
                let status = (said != NONE && !off).then(|| said.to_string());
                (*point, (status, how.to_string()))
            })
            .collect()
    }

    /// {slot: record} as kept.
    fn records(conn: &Connection) -> Vec<(String, Value)> {
        keep::Keep::on(conn)
            .notes(KIND)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|(slot, text)| Some((slot, serde_json::from_str(&text).ok()?)))
            .collect()
    }

    fn record_of(conn: &Connection, slot: Slot) -> Option<Value> {
        keep::Keep::on(conn)
            .note_get(KIND, &slot.id())
            .ok()
            .flatten()
            .and_then(|text| serde_json::from_str(&text).ok())
    }

    /// The record of `slot`; once the ticket moved ("done") the questions its other points still ask are taken
    /// back ("declined"): a Move on them would send it backwards.
    fn keep_record(
        conn: &mut Connection,
        now: i64,
        slot: Slot,
        status: &str,
        state: &str,
        said: &str,
        why: &str,
    ) {
        let Slot { key, point } = slot;
        if state == "done" {
            for (id, mut other) in Self::records(conn) {
                if other["key"] == key && other["state"] == "asked" {
                    other["state"] = json!("declined");
                    other["said"] = json!("");
                    let _ = keep::Keep::on(conn).note_put(KIND, &id, &other.to_string());
                }
            }
        }
        let record = json!({"key": key, "point": point, "status": status, "state": state, "said": said, "why": why, "at": now});
        let _ = keep::Keep::on(conn).note_put(KIND, &slot.id(), &record.to_string());
    }

    /// Move the ticket of `due` to its target for its point now, and keep what came of it.
    fn make(
        &self,
        conn: &mut Connection,
        jira: &Jira,
        due: &Due,
        columns: Option<&Columns>,
    ) -> Option<String> {
        let Due {
            slot,
            status,
            why,
            now,
        } = *due;
        let Slot { key, point } = slot;
        let what = format!("{key}: its move to {status} in Jira failed");
        if point == "pr" || point == "hand" {
            // Jira refuses Pending on a subtask with no time: log what the live sessions worked so far first
            prw_sessions::worked::Worked::of(self.state_dir).log_live(conn, jira, key);
        }
        match (Mover { jira }).to_status(slot, status, why, columns) {
            Ok(said) => {
                prw_errors::Record::recovered(self.state_dir, &slot.source());
                if said.starts_with(PAST) {
                    Self::keep_record(conn, now, slot, status, "declined", "", why);
                    return None;
                }
                Self::keep_record(conn, now, slot, status, final_state(&said), &said, why);
                Some(format!("{key}: {}", said.lines().next().unwrap_or("")))
            }
            Err(fail) => {
                let mut error = Report::new(&slot.source(), "error", &what);
                error.detail = Some(fail.to_string());
                error.fix_hint = Some("It is tried again at the next check.".into());
                error.send(self.state_dir);
                let said = format!(
                    "Move to {status} failed: {}; tried again at the next check",
                    fail.to_string().chars().take(200).collect::<String>()
                );
                Self::keep_record(conn, now, slot, status, "failed", &said, why);
                Some(format!("{key}: {what}"))
            }
        }
    }

    /// A question on a ticket that is done is taken back: nothing is left to move.
    fn withdraw_done(conn: &mut Connection, read: &Value) {
        let done: Vec<&str> = read::all(read)
            .into_iter()
            .filter(|row| read::done(row))
            .filter_map(|row| row["key"].as_str())
            .collect();
        for (slot, mut record) in Self::records(conn) {
            if record["state"] == "asked" && done.iter().any(|key| record["key"] == *key) {
                record["state"] = json!("declined");
                record["said"] = json!("");
                let _ = keep::Keep::on(conn).note_put(KIND, &slot, &record.to_string());
            }
        }
    }

    /// A question on a story point of a ticket that has a subtask still open is taken back: the point comes when none is.
    fn withdraw_held(conn: &mut Connection, read: &Value) {
        let prs = Pr::by_ticket(conn);
        let rows = read::all(read);
        for (slot, mut record) in Self::records(conn) {
            let key = record["key"].as_str().unwrap_or_default().to_string();
            if record["state"] == "asked"
                && record["point"] == "story"
                && Story::around(&rows, &key, &prs).open().is_some()
            {
                record["state"] = json!("declined");
                record["said"] = json!("");
                let _ = keep::Keep::on(conn).note_put(KIND, &slot, &record.to_string());
            }
        }
    }

    /// A "Jira has no way" line is read again like an open question: once its ticket is done, or at or past the move's
    /// target by the board's column order, the line is taken back. Before the target, on no column, with no board or with
    /// a failed column read, it stays.
    fn withdraw_unreachable(&self, conn: &mut Connection, jira: &Jira, read: &Value, now: i64) {
        for (_, record) in Self::records(conn) {
            let text = |field: &str| record[field].as_str().unwrap_or("").to_string();
            if text("state") != "unreachable" {
                continue;
            }
            let (key, point, target) = (text("key"), text("point"), text("status"));
            let (at, category) = standing(read, &key);
            let columns = Columns::for_key(self.state_dir, conn, jira, read, &key, now);
            if Columns::passed(columns.as_ref(), &at, &category, &target) {
                let slot = Slot {
                    key: &key,
                    point: &point,
                };
                Self::keep_record(conn, now, slot, &target, "declined", "", &text("why"));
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
        &self,
        conn: &mut Connection,
        jira: &Jira,
        read: &Value,
        now: i64,
    ) -> Vec<String> {
        let state_dir = self.state_dir;
        let wanted = self.rows();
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
        let reached: Vec<_> = Points::found(state_dir, conn, read)
            .into_iter()
            .filter(|(key, ..)| {
                !theirs.contains(key) && !theirs.contains(&story_of(key).unwrap_or_default())
            })
            .collect();
        self.forget_failures(conn, &reached, &wanted);
        Self::withdraw_done(conn, read);
        Self::withdraw_held(conn, read);
        self.withdraw_unreachable(conn, jira, read, now);
        let mut lines = Vec::new();
        for (key, point, words) in &reached {
            let Some((_, (status, how))) = wanted.iter().find(|(name, _)| name == point) else {
                continue;
            };
            let slot = Slot { key, point };
            let before = Self::record_of(conn, slot);
            let state = before.as_ref().and_then(|one| one["state"].as_str());
            let asked = state == Some("asked");
            if state.is_some_and(|state| !matches!(state, "failed" | "asked" | "waits")) {
                continue;
            }
            let Some(mut status) = status.clone() else {
                if *point == "merge" && !asked {
                    Self::keep_record(conn, now, slot, "", "none", "", words);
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
                    match Qa::read(jira, &story_of(key).unwrap_or_else(|| key.clone())) {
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
                        let due = Due {
                            slot,
                            status: &status,
                            why: words,
                            now,
                        };
                        lines.extend(self.keep_waiting(conn, &due, wait, before.as_ref()));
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
                prw_errors::Record::recovered(state_dir, &slot.source());
                let _ = keep::Keep::on(conn).note_del(KIND, &slot.id());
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
                prw_errors::Record::recovered(state_dir, &slot.source());
                Self::keep_record(conn, now, slot, &status, "declined", "", words);
            } else if let Some(link) = empty {
                // no QA note: nothing moves, Fully automatic too, until the note is written or "It needs none" is pressed
                let same = before
                    .as_ref()
                    .is_some_and(|one| one["note"] == true && one["status"] == status.as_str());
                if !same {
                    let record = json!({"key": key, "point": point, "status": status, "state": "asked", "note": true,
                    "said": EMPTY_NOTE, "url": link, "why": words, "at": now});
                    let _ = keep::Keep::on(conn).note_put(KIND, &slot.id(), &record.to_string());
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
                Self::keep_record(conn, now, slot, &status, "asked", &said, words);
                lines.push(format!("{key}: asks to move to {status}"));
            } else {
                let due = Due {
                    slot,
                    status: &status,
                    why: words,
                    now,
                };
                let made = self.make(conn, jira, &due, columns.as_ref());
                lines.extend(made);
            }
        }
        lines
    }

    /// Keep that the move of `due` waits for `wait`, the row's words and link; one line when the words are new. An unread run is
    /// one line in Errors, tried again at the next check; the other waits clear it.
    fn keep_waiting(
        &self,
        conn: &mut Connection,
        due: &Due,
        wait: &Wait,
        before: Option<&Value>,
    ) -> Option<String> {
        let Due {
            slot,
            status,
            why,
            now,
        } = *due;
        let Slot { key, .. } = slot;
        let (said, url) = wait.said();
        if let Wait::Unread(fail) = wait {
            let what = format!("{key}: main's run of its last merge was not read");
            let mut error = Report::new(&slot.source(), "error", &what);
            error.detail = Some(fail.clone());
            error.fix_hint = Some("It is tried again at the next check.".into());
            error.send(self.state_dir);
        } else {
            prw_errors::Record::recovered(self.state_dir, &slot.source());
        }
        let new = before.is_none_or(|one| one["said"] != said.as_str());
        let record = json!({"key": key, "point": slot.point, "status": status, "state": "waits", "said": said, "url": url, "why": why, "at": now});
        let _ = keep::Keep::on(conn).note_put(KIND, &slot.id(), &record.to_string());
        new.then(|| format!("{key}: {}", lowered(&said)))
    }

    /// A failed move that is not tried again (its point is no longer reached, or its row names another status or no move)
    /// goes from Errors and from the notes.
    fn forget_failures(
        &self,
        conn: &mut Connection,
        reached: &[(String, &'static str, String)],
        wanted: &[(&str, Row)],
    ) {
        for (id, record) in Self::records(conn) {
            let (key, point) = (
                record["key"].as_str().unwrap_or(""),
                record["point"].as_str().unwrap_or(""),
            );
            let still = reached.iter().any(|(k, p, _)| k == key && *p == point)
                && wanted.iter().any(|(p, (status, _))| {
                    *p == point && status.as_deref() == record["status"].as_str()
                });
            if matches!(record["state"].as_str(), Some("failed" | "waits")) && !still {
                prw_errors::Record::recovered(self.state_dir, &Slot { key, point }.source());
                let _ = keep::Keep::on(conn).note_del(KIND, &id);
            }
        }
    }

    /// Forget the "done" records of `key`'s points but the start: a fix PR after a reopen is to close the ticket again
    /// through the same rows. "declined" and "unreachable" stay.
    pub fn reopened(conn: &mut Connection, key: &str) {
        Self::forget_done(conn, key, |point| point != "start");
    }

    /// Forget the "done" record of `key`'s start: the fix session that starts moves a reopened ticket to In Progress.
    pub fn restarted(conn: &mut Connection, key: &str) {
        Self::forget_done(conn, key, |point| point == "start");
    }

    fn forget_done(conn: &mut Connection, key: &str, forgets: impl Fn(&str) -> bool) {
        for (id, record) in Self::records(conn) {
            if record["key"] == key
                && record["state"] == "done"
                && forgets(record["point"].as_str().unwrap_or(""))
            {
                let _ = keep::Keep::on(conn).note_del(KIND, &id);
            }
        }
    }

    /// Reopen `key` in Jira, on your ask (`prw ticket-reopen`): what it did, in the row's words.
    pub fn reopen(&self, key: &str) -> Result<String, crate::Error> {
        let refused = |fail: Fail| crate::Error::Refused(fail.to_string());
        let jira = Jira::open(self.state_dir).map_err(refused)?;
        let said = (Mover { jira: &jira }).reopen(key).map_err(refused)?;
        log::action(&format!("{key}: reopen asked in chat: {}", lowered(&said)));
        Ok(said)
    }

    /// Move (`yes`) or Not now on the question of `key`'s row: (ok, message when not). Move makes the move at once; a failed
    /// call answers not ok and the question stays.
    pub fn answer(
        &self,
        conn: &mut Connection,
        key: &str,
        point: &str,
        yes: bool,
    ) -> (bool, String) {
        let slot = Slot { key, point };
        let Some(record) = Self::record_of(conn, slot).filter(|one| one["state"] == "asked") else {
            return (false, "There is nothing to move.".into());
        };
        let (now, status, why) = (
            clock::now(),
            record["status"].as_str().unwrap_or("").to_string(),
            record["why"].as_str().unwrap_or("").to_string(),
        );
        if !yes {
            Self::keep_record(conn, now, slot, &status, "declined", "", &why);
            return (true, String::new());
        }
        let jira = match Jira::open(self.state_dir) {
            Ok(jira) => jira,
            Err(fail) => return (false, fail.to_string()),
        };
        let read = Read::kept(conn);
        let columns = Columns::for_key(self.state_dir, conn, &jira, &read, key, now);
        match (Mover { jira: &jira }).to_status(slot, &status, &why, columns.as_ref()) {
            Ok(said) if said.starts_with(PAST) => {
                Self::keep_record(conn, now, slot, &status, "declined", "", &why);
                (true, said)
            }
            Ok(said) => {
                Self::keep_record(conn, now, slot, &status, final_state(&said), &said, &why);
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
        let mut all = Self::records(conn);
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
}
