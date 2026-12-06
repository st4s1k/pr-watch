use std::collections::HashMap;

use prw_core::claimed::story_in;
use prw_core::config::Settings;
use prw_core::jira::Fail;
use prw_core::jirarest::JiraRest;
use prw_core::log;
use prw_core::state::State;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::table::{Registry, Who};
use prw_core::ticketboard::TicketBoard;
use prw_core::{clock, keep};
use prw_errors::Report;
use prw_jira::JiraTracker;
use serde_json::{json, Value};

use crate::claims::Claims;
use crate::columns::Columns;
use crate::event::StepEvent;
use crate::lefthand::LeftByHand;
use crate::mover::{Mover, Note, Qa, EMPTY_NOTE, PAST, STUCK};
use crate::path;
use crate::points;
use crate::prs::Pr;
use crate::read::{self, Read};
use crate::standing::{column_of, reached, source, stuck, Owed, Round, Slot, Standing, KIND};
use crate::step::{Column, Step};
use crate::storywait::Wait;
use crate::ticket::Ticket;

pub use crate::mover::NOT_YET;

pub const NONE: &str = "—";
const DEFAULT: [(&str, &str, &str); 5] = [
    ("start", "In Progress", "auto"),
    ("pr", "Pending", "auto"),
    ("merge", "Closed", "auto"),
    ("story", "Ready to Test", "ask"),
    ("hand", "Pending", "auto"),
];
pub const POINTS: [&str; 5] = ["start", "pr", "merge", "story", "hand"];

pub type Row = (Option<String>, String);

pub(crate) fn lowered(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or(String::new(), |first| {
        first.to_lowercase().chain(chars).collect()
    })
}

#[derive(Clone, Copy)]
struct Due<'a> {
    key: &'a str,
    step: Option<Step>,
    column: Column,
    owes: bool,
    last: bool,
}

#[derive(Clone, Copy)]
struct Move<'a> {
    slot: Slot<'a>,
    status: &'a str,
    why: &'a str,
    columns: Option<&'a Columns>,
}

enum Turn {
    Passed,
    At(String),
    Holds(Value),
    Blocked { wait_stands: bool },
    Way,
}

pub struct Moves<'a> {
    pub state_dir: &'a StateDir,
}

struct Check<'a> {
    board: &'a dyn TicketBoard,
    jira: &'a dyn JiraRest,
    claims: &'a Claims<'a>,
    round: &'a Round<'a>,
    wanted: &'a [(&'static str, Row)],
    full: bool,
    now: i64,
}

impl Moves<'_> {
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

    fn flag(conn: &Connection, key: &str) -> Option<Value> {
        keep::Keep::on(conn)
            .note_get(KIND, key)
            .ok()
            .flatten()
            .and_then(|text| serde_json::from_str(&text).ok())
    }

    fn put(conn: &Connection, key: &str, flag: &Value) {
        let _ = keep::Keep::on(conn).note_put(KIND, key, &flag.to_string());
    }

    fn clear(&self, conn: &Connection, key: &str) {
        if Self::flag(conn, key).is_some_and(|flag| flag["error"] == true) {
            prw_errors::Record::recovered(self.state_dir, &source(key));
        }
        let _ = keep::Keep::on(conn).note_del(KIND, key);
    }

    fn forget_old(&self, conn: &Connection) {
        for (name, _) in keep::Keep::on(conn).notes(KIND).unwrap_or_default() {
            if name.contains(':') {
                prw_errors::Record::recovered(self.state_dir, &source(&name));
                let _ = keep::Keep::on(conn).note_del(KIND, &name);
            }
        }
    }

    fn due<'r>(&self, conn: &Connection, round: &'r Round) -> Vec<Due<'r>> {
        let theirs = points::foreign(round.read);
        let steps = Ticket::with_steps(conn, &round.rows);
        let finished = |key: &str| round.prs.get(key).is_some_and(|prs| points::finished(prs));
        round
            .rows
            .iter()
            .filter_map(|row| {
                let key = row["key"].as_str()?;
                let step = steps.get(key).and_then(Ticket::step);
                let owes = row["mine"] == true
                    && !theirs.contains(key)
                    && !story_in(row).is_some_and(|story| theirs.contains(story));
                match step {
                    Some(Step::Done) => {
                        let last = owes
                            && finished(key)
                            && round.story_of(key).is_some_and(|story| {
                                Self::last_of(round, &steps, key, story, &finished)
                            });
                        let by_hand = owes
                            && finished(key)
                            && LeftByHand::left(self.state_dir, conn, key).is_some();
                        (last || by_hand).then_some(Due {
                            key,
                            step,
                            column: Column::Merged,
                            owes,
                            last,
                        })
                    }
                    Some(step) if owes => Some(Due {
                        key,
                        step: Some(step),
                        column: column_of(step)?,
                        owes,
                        last: false,
                    }),
                    Some(Step::MovingJira | Step::YourCall) => Some(Due {
                        key,
                        step,
                        column: Column::Merged,
                        owes,
                        last: false,
                    }),
                    Some(_) => None,
                    None => (owes && finished(key)).then_some(Due {
                        key,
                        step,
                        column: Column::Merged,
                        owes,
                        last: false,
                    }),
                }
            })
            .collect()
    }

    fn last_of(
        round: &Round,
        steps: &HashMap<String, Ticket>,
        key: &str,
        story: &str,
        finished: &dyn Fn(&str) -> bool,
    ) -> bool {
        round
            .rows
            .iter()
            .filter_map(|row| row["key"].as_str())
            .filter(|other| *other != key && round.story_of(other) == Some(story))
            .all(|other| match steps.get(other).and_then(Ticket::step) {
                Some(Step::Local | Step::MovingJira | Step::YourCall | Step::Over) => false,
                Some(Step::Done) => !finished(other) || other > key,
                _ => true,
            })
    }

    pub fn follow(
        &self,
        reg: &Registry,
        conn: &mut Connection,
        board: &dyn TicketBoard,
        jira: &dyn JiraRest,
        claims: &Claims<'_>,
        read: &Value,
        now: i64,
    ) -> Vec<String> {
        self.forget_old(conn);
        let round = Round {
            read,
            rows: read::all(read),
            prs: Pr::by_ticket_as(conn, false),
        };
        let wanted = self.rows();
        let check = Check {
            board,
            jira,
            claims,
            round: &round,
            wanted: &wanted,
            full: crate::autofix::AutoFix {
                state_dir: self.state_dir,
            }
            .top(),
            now,
        };
        let due = self.due(conn, &round);
        for (name, _) in keep::Keep::on(conn).notes(KIND).unwrap_or_default() {
            if !due.iter().any(|one| one.key == name) {
                self.clear(conn, &name);
            }
        }
        let mut lines = Vec::new();
        for one in &due {
            lines.extend(self.reconcile(reg, conn, &check, one));
        }
        lines
    }

    fn reconcile(
        &self,
        reg: &Registry,
        conn: &mut Connection,
        check: &Check,
        due: &Due,
    ) -> Vec<String> {
        let Due {
            key,
            step,
            column,
            owes,
            last,
        } = *due;
        let step_id = step.map_or("", |step| step.def().id);
        let kept = Self::flag(conn, key);
        let before = kept.clone().filter(|flag| flag["column"] == column.word());
        let mut owed = if owes {
            check.round.owed(self.state_dir, conn, key, column)
        } else {
            Vec::new()
        };
        if step == Some(Step::Done) {
            owed.retain(|one| last && one.point == "story" && one.issue != key);
        }
        let mut lines = Vec::new();
        let (mut holds, mut blocked, mut keeps, mut way) = (None, false, None, false);
        let mut hand_at: Option<String> = None;
        let again = step == Some(Step::YourCall);
        for one in &owed {
            let (turn, said) = self.turn(conn, check, one, before.as_ref(), again);
            lines.extend(said);
            match turn {
                Turn::Passed => {}
                Turn::At(status) => {
                    if one.point == "hand" {
                        hand_at = Some(status);
                    }
                }
                Turn::Holds(flag) => {
                    holds = Some(flag);
                    break;
                }
                Turn::Blocked { wait_stands } => {
                    blocked = true;
                    keeps = Some(wait_stands);
                    break;
                }
                Turn::Way => {
                    way = true;
                    break;
                }
            }
        }
        let closed = hand_at.is_some() && self.carries(conn, check.round, key);
        let asking = holds.as_ref().is_some_and(|flag| flag["carry"] == true);
        let declined = before
            .as_ref()
            .map_or(json!([]), |flag| flag["declined"].clone());
        let flag = match keeps {
            Some(wait_stands) => before.filter(|flag| wait_stands || flag["state"] != "waits"),
            None => holds.filter(|_| !way),
        };
        if kept.is_some_and(|flag| flag["error"] == true)
            && !flag.as_ref().is_some_and(|flag| flag["error"] == true)
        {
            prw_errors::Record::recovered(self.state_dir, &source(key));
        }
        match flag {
            Some(mut flag) => {
                flag["column"] = json!(column.word());
                flag["step"] = json!(step_id);
                flag["declined"] = declined;
                Self::put(conn, key, &flag);
            }
            None if declined.as_array().is_some_and(|list| !list.is_empty()) => Self::put(
                conn,
                key,
                &json!({"column": column.word(), "step": step_id, "state": "declined", "declined": declined}),
            ),
            None => self.clear(conn, key),
        }
        let stuck = Self::flag(conn, key).filter(|flag| flag["state"] == "stuck");
        let settled =
            !blocked && Self::flag(conn, key).is_none_or(|flag| flag["state"] == "declined");
        let next = match (step, stuck) {
            (Some(Step::MovingJira), Some(flag)) => {
                let said = flag["said"].as_str().unwrap_or("");
                let why = said.lines().next().unwrap_or("").to_string();
                Some((StepEvent::NoWay, why))
            }
            (Some(Step::YourCall), _) if way => {
                Some((StepEvent::Way, "Jira offers a way again".to_string()))
            }
            (Some(Step::MovingJira | Step::YourCall), _) if settled => {
                Some((StepEvent::InJira, "Jira is at its status".to_string()))
            }
            _ => None,
        };
        if step == Some(Step::Done) || asking || matches!(next, Some((StepEvent::InJira, _))) {
            lines.extend(self.left(reg, conn, check, key, hand_at, closed));
        }
        if let Some((event, why)) = next {
            lines.extend(Self::step_on(reg, conn, key, event, &why, check.now));
        }
        lines
    }

    fn left(
        &self,
        reg: &Registry,
        conn: &mut Connection,
        check: &Check,
        key: &str,
        hand_at: Option<String>,
        closed: bool,
    ) -> Option<String> {
        let at = Standing::of(check.round.read, key);
        if closed || at.category == read::DONE {
            LeftByHand::clear(check.claims, reg, conn, key, check.now);
            return None;
        }
        let left = LeftByHand {
            state_dir: self.state_dir,
            key,
            prs: check.round.prs.get(key).map_or(&[], Vec::as_slice),
        };
        left.keep(
            check.claims,
            reg,
            conn,
            &hand_at.unwrap_or(at.status),
            check.now,
        )
    }

    fn step_on(
        reg: &Registry,
        conn: &mut Connection,
        key: &str,
        event: StepEvent,
        why: &str,
        now: i64,
    ) -> Option<String> {
        let moved = Ticket::of(conn, key).advance((conn, reg), (event, why), Who::Check, now);
        let Ok(prw_core::door::Moved::Moved { from, to, .. }) = moved else {
            return None;
        };
        let line = format!("{key}: {from} → {to}: {why}");
        log::action(&line);
        Some(line)
    }

    fn turn(
        &self,
        conn: &mut Connection,
        check: &Check,
        one: &Owed,
        before: Option<&Value>,
        again: bool,
    ) -> (Turn, Option<String>) {
        let Check {
            board,
            jira,
            round,
            wanted,
            full,
            now,
            ..
        } = *check;
        let state_dir = self.state_dir;
        let Owed {
            issue,
            point,
            words: why,
        } = one;
        let carries = *point == "hand" && self.carries(conn, round, issue);
        let row: &str = if carries { "merge" } else { point };
        let Some((_, (Some(status), how))) = wanted.iter().find(|(name, _)| *name == row) else {
            return (Turn::Passed, None);
        };
        let how = if carries { "ask" } else { how };
        let slot = Slot { key: issue, point };
        let mine = before.filter(|flag| flag["issue"] == issue.as_str() && flag["point"] == *point);
        let id = format!("{issue}:{point}");
        if before.is_some_and(|flag| {
            flag["declined"]
                .as_array()
                .is_some_and(|list| list.iter().any(|one| *one == id.as_str()))
        }) {
            return (Turn::Passed, None);
        }
        let at = Standing::of(round.read, issue);
        let columns = Columns::for_key(state_dir, conn, board, round.read, issue, now);
        let passed = |target: &str| reached(columns.as_ref(), &at, target);
        if let Some(stuck) = mine.filter(|flag| {
            flag["state"] == "stuck"
                && flag["from"] == at.status.as_str()
                && !flag["target"].as_str().is_some_and(passed)
        }) {
            if again {
                let target = stuck["target"].as_str().unwrap_or("");
                if matches!((Mover { jira }).way(issue, target), Ok(true)) {
                    let line = format!("{issue}: Jira offers a way to {target} again");
                    return (Turn::Way, Some(line));
                }
            }
            return (Turn::Holds(stuck.clone()), None);
        }
        let noted = |target: &str| {
            if *point == "merge" || *point == "story" {
                let story = round.story_of(issue).unwrap_or(issue);
                match Qa::read(jira, story) {
                    Ok(Qa::Cannot) => Ok(Note::Target("Closed".to_string())),
                    Ok(Qa::Empty(link)) if *point == "story" => Ok(Note::Empty(link)),
                    Ok(_) => Ok(Note::Target(target.to_string())),
                    Err(fail) => Err(format!("{issue}: its status comment was not read: {fail}")),
                }
            } else {
                Ok(Note::Target(target.to_string()))
            }
        };
        let flag = |state: &str, target: &str, said: &str| json!({"issue": issue, "point": point, "target": target, "state": state, "said": said, "url": "", "note": false, "from": "", "error": false, "at": now});
        let waiting = if *point == "story" {
            Wait::of(state_dir, conn, check.claims.reads, round.read, issue, now)
        } else {
            None
        };
        if let Some(wait) = &waiting {
            let target = if passed(status) {
                noted(status).map(|note| note.target(status))
            } else {
                Ok(status.clone())
            };
            match target {
                Ok(target) if passed(&target) => {}
                Ok(_) => return self.waits(wait, flag("waits", status, ""), slot, mine),
                Err(line) => return (Turn::Blocked { wait_stands: true }, Some(line)),
            }
        }
        let mut empty = None;
        let status = match noted(status) {
            Ok(Note::Target(target)) => target,
            Ok(Note::Empty(link)) => {
                empty = Some(link);
                status.clone()
            }
            Err(line) => return (Turn::Blocked { wait_stands: false }, Some(line)),
        };
        if path::plain(&at.status) == path::plain(&status) {
            if carries {
                if let Err(fail) = self.hand_over(conn, jira, round, issue) {
                    let line = format!("{issue}: its by-hand checks were not carried: {fail}");
                    return (Turn::Blocked { wait_stands: false }, Some(line));
                }
            }
            return (Turn::At(status), None);
        }
        if passed(&status) {
            return (Turn::Passed, None);
        }
        let same =
            mine.is_some_and(|flag| flag["state"] == "asked" && flag["target"] == status.as_str());
        if let Some(link) = empty {
            let mut asked = flag("asked", &status, EMPTY_NOTE);
            (asked["note"], asked["url"]) = (json!(true), json!(link));
            let new = !(same && mine.is_some_and(|flag| flag["note"] == true));
            return (
                Turn::Holds(asked),
                new.then(|| format!("{issue}: asks for its QA note")),
            );
        }
        if same && !full && mine.is_some_and(|flag| flag["note"] != true) {
            return (Turn::Holds(mine.cloned().unwrap_or_default()), None);
        }
        if how == "ask" && !full {
            let said = if carries {
                format!("Close {issue}? Its by-hand checks go to its story's For QA.")
            } else {
                format!("{}. Move it to {status}?", lowered(why))
            };
            let mut asked = flag("asked", &status, &said);
            asked["carry"] = json!(carries);
            return (
                Turn::Holds(asked),
                Some(format!("{issue}: asks to move to {status}")),
            );
        }
        let made = Move {
            slot,
            status: &status,
            why,
            columns: columns.as_ref(),
        };
        self.make(conn, check, &made, flag)
    }

    fn carries(&self, conn: &Connection, round: &Round, key: &str) -> bool {
        let block = Settings::of(self.state_dir).setting("tickets");
        round.story_of(key).is_some()
            && block["jira_moves"]["hand"]["subtask"] != "row"
            && LeftByHand::left(self.state_dir, conn, key).is_some()
    }

    fn hand_over(
        &self,
        conn: &Connection,
        jira: &dyn JiraRest,
        round: &Round,
        key: &str,
    ) -> Result<(), Fail> {
        let (Some(story), Some(text)) = (
            round.story_of(key),
            LeftByHand::left(self.state_dir, conn, key),
        ) else {
            return Ok(());
        };
        prw_jira::ByHand {
            tracker: &JiraTracker::of(jira),
            conn,
        }
        .carry(story, key, &text)
        .map_err(|failure| Fail::Failed {
            status: None,
            line: failure.line,
        })
    }

    fn waits(
        &self,
        wait: &Wait,
        mut flag: Value,
        slot: Slot,
        before: Option<&Value>,
    ) -> (Turn, Option<String>) {
        let (said, url) = wait.said(flag["at"].as_i64().unwrap_or(0));
        let unread = if let Wait::Unread(fail) = wait {
            let what = format!("{}: main's run of its last merge was not read", slot.key);
            let mut error = Report::new(&source(slot.key), "error", &what);
            error.detail = Some(fail.clone());
            error.fix_hint = Some("It is tried again at the next check.".into());
            error.send(self.state_dir);
            true
        } else {
            false
        };
        let new = before.is_none_or(|one| one["said"] != said.as_str());
        let line = new.then(|| format!("{}: {}", slot.key, lowered(&said)));
        flag["said"] = json!(said);
        flag["url"] = json!(url);
        flag["error"] = json!(unread);
        (Turn::Holds(flag), line)
    }

    fn make(
        &self,
        conn: &mut Connection,
        check: &Check,
        made: &Move,
        flag: impl Fn(&str, &str, &str) -> Value,
    ) -> (Turn, Option<String>) {
        let Check {
            board, jira, round, ..
        } = *check;
        let Move {
            slot,
            status,
            why,
            columns,
        } = *made;
        let Slot { key, point } = slot;
        let what = format!("{key}: its move to {status} in Jira failed");
        if point == "pr" || point == "hand" {
            prw_sessions::worked::Worked::of(self.state_dir).log_live(conn, board, key);
        }
        let moved = if point == "hand" && self.carries(conn, round, key) {
            self.hand_over(conn, jira, round, key)
        } else {
            Ok(())
        }
        .and_then(|()| (Mover { jira }).to_status(slot, status, why, columns));
        match moved {
            Ok(said) if said.starts_with(STUCK) => {
                let from = Standing::of(round.read, key).status;
                (
                    Turn::Holds(stuck(flag("stuck", status, ""), &said, &from)),
                    Some(format!("{key}: {}", said.lines().next().unwrap_or(""))),
                )
            }
            Ok(said) if said.starts_with(PAST) => (Turn::Passed, None),
            Ok(said) => (
                Turn::At(status.to_string()),
                Some(format!("{key}: {}", said.lines().next().unwrap_or(""))),
            ),
            Err(fail) => {
                let mut error = Report::new(&source(key), "error", &what);
                error.detail = Some(fail.to_string());
                error.fix_hint = Some("It is tried again at the next check.".into());
                error.send(self.state_dir);
                let said = format!(
                    "Move to {status} failed: {}; tried again at the next check",
                    fail.to_string().chars().take(200).collect::<String>()
                );
                let mut failed = flag("failed", status, &said);
                failed["error"] = json!(true);
                (Turn::Holds(failed), Some(what))
            }
        }
    }

    pub fn reopen(
        &self,
        jira: Result<&dyn JiraRest, &Fail>,
        key: &str,
    ) -> Result<String, crate::Error> {
        let refused = |fail: &Fail| crate::Error::Refused(fail.to_string());
        let jira = jira.map_err(refused)?;
        let said = (Mover { jira })
            .reopen(key)
            .map_err(|fail| crate::Error::Refused(fail.to_string()))?;
        log::action(&format!("{key}: reopen asked in chat: {}", lowered(&said)));
        Ok(said)
    }

    fn owes_one(&self, conn: &Connection, key: &str) -> bool {
        let read = Read::kept(conn);
        let round = Round {
            rows: read::all(&read),
            read: &read,
            prs: Pr::by_ticket_as(conn, false),
        };
        round.owed(self.state_dir, conn, key, Column::Merged).len() <= 1
    }

    pub(crate) fn answer(
        &self,
        reg: &Registry,
        conn: &mut Connection,
        board: &dyn TicketBoard,
        jira: Result<&dyn JiraRest, &Fail>,
        claims: &Claims<'_>,
        slot: Slot<'_>,
        yes: bool,
    ) -> (bool, String) {
        let Slot { key, point } = slot;
        let Some(mut flag) = Self::flag(conn, key).filter(|flag| {
            (flag["state"] == "asked" || flag["state"] == "stuck") && flag["point"] == point
        }) else {
            return (false, "There is nothing to move.".into());
        };
        let text = |name: &str| flag[name].as_str().unwrap_or("").to_string();
        let (issue, target) = (text("issue"), text("target"));
        if !yes {
            let moving = matches!(
                Ticket::of(conn, key).step(),
                Some(Step::MovingJira | Step::YourCall)
            );
            if moving && self.owes_one(conn, key) {
                let moved = Ticket::of(conn, key).advance(
                    (conn, reg),
                    (StepEvent::NotNow, "you said not now"),
                    Who::You,
                    clock::now(),
                );
                if let Err(why) = moved {
                    return (false, why.to_string());
                }
                self.clear(conn, key);
                return (true, String::new());
            }
            let mut declined = flag["declined"].as_array().cloned().unwrap_or_default();
            declined.push(json!(format!("{issue}:{point}")));
            flag = json!({"column": flag["column"], "step": flag["step"], "state": "declined", "declined": declined});
            Self::put(conn, key, &flag);
            return (true, String::new());
        }
        let jira = match jira {
            Ok(jira) => jira,
            Err(fail) => return (false, fail.to_string()),
        };
        let read = Read::kept(conn);
        let columns = Columns::for_key(self.state_dir, conn, board, &read, &issue, clock::now());
        let slot = Slot { key: &issue, point };
        let moved = if flag["carry"] == true {
            let round = Round {
                rows: read::all(&read),
                read: &read,
                prs: Pr::by_ticket_as(conn, false),
            };
            self.hand_over(conn, jira, &round, &issue)
        } else {
            Ok(())
        }
        .and_then(|()| {
            (Mover { jira }).to_status(slot, &target, "you said move", columns.as_ref())
        });
        match moved {
            Ok(said) if said.starts_with(STUCK) => {
                let from = Standing::of(&read, &issue).status;
                Self::put(conn, key, &stuck(flag, &said, &from));
                (true, String::new())
            }
            Ok(said) => {
                if flag["carry"] == true {
                    LeftByHand::clear(claims, reg, conn, key, clock::now());
                }
                let declined = flag["declined"].clone();
                if declined.as_array().is_some_and(|list| !list.is_empty()) {
                    flag = json!({"column": flag["column"], "step": flag["step"], "state": "declined", "declined": declined});
                    Self::put(conn, key, &flag);
                } else {
                    self.clear(conn, key);
                }
                (
                    true,
                    if said.starts_with(PAST) {
                        said
                    } else {
                        String::new()
                    },
                )
            }
            Err(fail) => (
                false,
                format!(
                    "Move to {target} failed: {}",
                    fail.to_string().chars().take(200).collect::<String>()
                ),
            ),
        }
    }

    pub fn line(conn: &Connection, key: &str, step: Option<Step>) -> Option<Value> {
        let flag = Self::flag(conn, key)?;
        let column = match step {
            Some(Step::Done) | None => Column::Merged,
            Some(step) => column_of(step)?,
        };
        if flag["state"] == "declined" || flag["column"] != column.word() {
            return None;
        }
        let words = flag["said"].as_str().unwrap_or("");
        let (text, hover) = words.split_once('\n').unwrap_or((words, ""));
        let asked =
            flag["state"] == "asked" || (flag["state"] == "stuck" && step == Some(Step::YourCall));
        Some(json!({"text": text, "hover": hover,
            "ask": if asked { json!({"point": flag["point"], "note": flag["note"] == true, "carry": flag["carry"] == true}) } else { Value::Null },
            "failed": text.starts_with("Move to"), "waits": flag["state"] == "waits",
            "href": flag["url"].as_str().filter(|url| !url.is_empty()), "stuck": text.starts_with(STUCK)}))
    }
}

#[cfg(test)]
#[path = "tests/moves.rs"]
mod tests;
