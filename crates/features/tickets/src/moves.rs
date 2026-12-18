use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use prw_core::config::Settings;
use prw_core::jira::Fail;
use prw_core::log::{self, OrLog};
use prw_core::table::Who;
use prw_core::ticketboard::TicketBoard;
use prw_sessions::lane::Lane;
use prw_store::claimed::story_in;
use prw_store::keep;
use prw_store::registry::Registry;
use prw_store::store::Db;
use prw_types::clock;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::claims::Claims;
use crate::columns::Columns;
use crate::event::StepEvent;
use crate::lefthand::LeftByHand;
use crate::mover::{Mover, Qa, PAST, STUCK};
use crate::path;
use crate::points;
use crate::prs::Pr;
use crate::read::{self, Read};
use crate::rules::moves::{
    before, lowered, Fact, Known, Left, Need, Owing, Row, Settle, Turn, Turned,
};
use crate::rules::standin::StandInInput;
use crate::standing::{column_of, source, stuck, Owed, Round, Slot, Standing, KIND};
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

#[derive(Clone, Copy)]
struct Due<'a> {
    key: &'a str,
    step: Option<Step>,
    column: Column,
    owes: bool,
    last: bool,
    standin: bool,
}

fn story_status<'a>(wanted: &'a [(&'static str, Row)]) -> Option<&'a str> {
    wanted
        .iter()
        .find(|(name, _)| *name == "story")
        .and_then(|(_, (status, _))| status.as_deref())
}

pub struct Moves<'a> {
    pub state_dir: &'a StateDir,
}

struct Check<'a> {
    board: &'a dyn TicketBoard,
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

    fn flag(conn: &Db, key: &str) -> Option<Value> {
        keep::Keep::on(conn)
            .note_get(KIND, key)
            .ok()
            .flatten()
            .and_then(|text| serde_json::from_str(&text).ok())
    }

    fn put(conn: &Db, key: &str, flag: &Value) {
        keep::Keep::on(conn)
            .note_put(KIND, key, &flag.to_string())
            .or_log("ticket move flag");
    }

    fn clear(&self, conn: &Db, key: &str) {
        if Self::flag(conn, key).is_some_and(|flag| flag["error"] == true) {
            prw_errors::Record::recovered(self.state_dir, &source(key));
        }
        keep::Keep::on(conn)
            .note_del(KIND, key)
            .or_log("ticket move flag");
    }

    fn forget_old(&self, conn: &Db) {
        for (name, _) in keep::Keep::on(conn).notes(KIND).unwrap_or_default() {
            if name.contains(':') {
                prw_errors::Record::recovered(self.state_dir, &source(&name));
                keep::Keep::on(conn)
                    .note_del(KIND, &name)
                    .or_log("ticket move flag");
            }
        }
    }

    fn due<'r>(&self, conn: &Db, round: &'r Round, target: Option<&str>) -> Vec<Due<'r>> {
        let theirs = points::foreign(round.read);
        let steps = Ticket::with_steps(conn, &round.rows);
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
                        let done = round.finished(key);
                        let last = owes
                            && done
                            && round.story_of(key).is_some_and(|story| {
                                Self::last_of(round, &steps, key, story, target)
                            });
                        let by_hand =
                            owes && done && LeftByHand::left(self.state_dir, conn, key).is_some();
                        let standin = owes
                            && done
                            && target.is_some_and(|status| {
                                path::plain(&Standing::of(round.read, key).status)
                                    == path::plain(status)
                            });
                        (last || by_hand || standin).then_some(Due {
                            key,
                            step,
                            column: Column::Merged,
                            owes,
                            last,
                            standin,
                        })
                    }
                    Some(step) if owes => Some(Due {
                        key,
                        step: Some(step),
                        column: column_of(step)?,
                        owes,
                        last: false,
                        standin: false,
                    }),
                    Some(Step::MovingJira | Step::YourCall) => Some(Due {
                        key,
                        step,
                        column: Column::Merged,
                        owes,
                        last: false,
                        standin: false,
                    }),
                    Some(_) => None,
                    None => (owes && round.finished(key)).then_some(Due {
                        key,
                        step,
                        column: Column::Merged,
                        owes,
                        last: false,
                        standin: false,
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
        target: Option<&str>,
    ) -> bool {
        let key_at = target.is_some_and(|status| {
            path::plain(&Standing::of(round.read, key).status) == path::plain(status)
        });
        round
            .rows
            .iter()
            .filter_map(|row| row["key"].as_str())
            .filter(|other| *other != key && round.story_of(other) == Some(story))
            .all(|other| match steps.get(other).and_then(Ticket::step) {
                Some(Step::Local | Step::MovingJira | Step::YourCall | Step::Over) => false,
                Some(Step::Done) => {
                    if !round.finished(other) {
                        return true;
                    }
                    let other_at = target.is_some_and(|status| {
                        path::plain(&Standing::of(round.read, other).status) == path::plain(status)
                    });
                    match (key_at, other_at) {
                        (true, false) => true,
                        (false, true) => false,
                        _ => other > key,
                    }
                }
                _ => true,
            })
    }

    pub fn follow(
        &self,
        reg: &Registry,
        conn: &mut Db,
        board: &dyn TicketBoard,
        claims: &Claims<'_>,
        read: &Value,
        now: i64,
    ) -> Vec<String> {
        self.forget_old(conn);
        let round = Round {
            read,
            rows: read::all(read),
            prs: Pr::by_ticket_as(conn, false),
            delivered: Pr::merged_notes(conn),
        };
        let wanted = self.rows();
        let check = Check {
            board,
            claims,
            round: &round,
            wanted: &wanted,
            full: crate::autofix::AutoFix {
                state_dir: self.state_dir,
            }
            .top(),
            now,
        };
        let due = self.due(conn, &round, story_status(&wanted));
        for (name, _) in keep::Keep::on(conn).notes(KIND).unwrap_or_default() {
            if !due.iter().any(|one| one.key == name) {
                self.clear(conn, &name);
            }
        }
        let mut lines = Vec::new();
        let mut stories_moved = HashSet::new();
        for one in &due {
            lines.extend(self.reconcile(reg, conn, &check, one, &mut stories_moved));
        }
        lines
    }

    fn reconcile(
        &self,
        reg: &Registry,
        conn: &mut Db,
        check: &Check,
        due: &Due,
        stories_moved: &mut HashSet<String>,
    ) -> Vec<String> {
        let Due {
            key,
            step,
            column,
            owes,
            last,
            standin,
        } = *due;
        let kept = Self::flag(conn, key);
        let before = before(kept.as_ref(), column);
        let target = story_status(check.wanted);
        let mut owed = if owes {
            check.round.owed(self.state_dir, conn, key, column, target)
        } else {
            Vec::new()
        };
        if step == Some(Step::Done) {
            owed.retain(|one| {
                (last && one.point == "story" && one.issue != key)
                    || (standin && one.point == "merge" && one.issue == key)
            });
        }
        let mut lines = Vec::new();
        let mut turns = Vec::new();
        let again = step == Some(Step::YourCall);
        for one in &owed {
            let turned = self.turn(conn, check, one, before, again, stories_moved);
            if one.point == "story" && matches!(turned.turn, Turn::At(_)) {
                stories_moved.insert(one.issue.clone());
            }
            lines.extend(turned.line);
            for action in &turned.actions {
                action.report(self.state_dir);
            }
            let ends = turned.turn.ends();
            turns.push((one.point, turned.turn));
            if ends {
                break;
            }
        }
        let settled = Settle {
            step,
            column,
            kept: kept.as_ref(),
            turns: &turns,
            carries: self.carries(conn, check.round, key),
        }
        .decide();
        if settled.recovered {
            prw_errors::Record::recovered(self.state_dir, &source(key));
        }
        match &settled.flag {
            Some(flag) => Self::put(conn, key, flag),
            None => self.clear(conn, key),
        }
        if let Some(Left { hand_at, closed }) = settled.left {
            lines.extend(self.left(reg, conn, check, key, hand_at, closed));
        }
        if let Some((event, why)) = settled.next {
            lines.extend(Self::step_on(reg, conn, key, event, &why, check.now));
        }
        lines
    }

    fn left(
        &self,
        reg: &Registry,
        conn: &mut Db,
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
        conn: &mut Db,
        key: &str,
        event: StepEvent,
        why: &str,
        now: i64,
    ) -> Option<String> {
        let moved = Ticket::of(conn, key).advance(conn, reg, event, why, Who::Check, now);
        let Ok(prw_store::door::Moved::Moved { from, to, .. }) = moved else {
            return None;
        };
        let line = format!("{key}: {from} → {to}: {why}");
        log::action(&line);
        Some(line)
    }

    fn turn(
        &self,
        conn: &mut Db,
        check: &Check,
        one: &Owed,
        before: Option<&Value>,
        again: bool,
        stories_moved: &HashSet<String>,
    ) -> Turned {
        let at = Standing::of(check.round.read, &one.issue);
        let standin = (one.point == "merge")
            .then(|| check.round.story_of(&one.issue))
            .flatten()
            .map(|story| StandInInput {
                finish_in_jira: Ticket::finishes(self.state_dir),
                story_yours: check.round.yours(story),
                teammates: check.round.teammates(story),
                own: check.round.own_subtasks(conn, story),
                story_at: Standing::of(check.round.read, story),
                story_moved: stories_moved.contains(story),
            });
        let owing = Owing {
            owed: one,
            carries: one.point == "hand" && self.carries(conn, check.round, &one.issue),
            wanted: check.wanted,
            before,
            at: &at,
            again,
            full: check.full,
            now: check.now,
            standin,
        };
        let mut known = Known::default();
        loop {
            match owing.decide(&known) {
                Ok(turned) => return turned,
                Err(need) => self.learn(conn, check, &owing, need, &mut known),
            }
        }
    }

    fn learn(&self, conn: &mut Db, check: &Check, owing: &Owing, need: Need, known: &mut Known) {
        let Check {
            board, round, now, ..
        } = *check;
        let issue = owing.owed.issue.as_str();
        match need {
            Need::Columns => {
                known.columns = Fact::Read(Columns::for_key(
                    self.state_dir,
                    conn,
                    board,
                    round.read,
                    issue,
                    now,
                ));
            }
            Need::Way(target) => {
                known.way = Some(matches!((Mover { board }).way(issue, &target), Ok(true)));
            }
            Need::Wait => {
                let wait = if owing.owed.point == "merge" {
                    round.story_of(issue).and_then(|story| {
                        Wait::own_of(
                            self.state_dir,
                            conn,
                            check.claims.run.reads,
                            &round.rows,
                            story,
                            now,
                        )
                    })
                } else {
                    Wait::of(
                        self.state_dir,
                        conn,
                        check.claims.run.reads,
                        round.read,
                        issue,
                        now,
                    )
                };
                known.wait = Fact::Read(wait);
            }
            Need::Qa => {
                let story = round.story_of(issue).unwrap_or(issue);
                known.qa = Some(Qa::read(board, story));
            }
            Need::Carry => {
                known.carried = Some(self.hand_over(conn, board, round, issue));
            }
            Need::Move(status) => {
                let columns = known.columns.found();
                let moved = self.make(conn, check, owing, &status, columns);
                known.moved = Some(moved);
            }
        }
    }

    fn carries(&self, conn: &Db, round: &Round, key: &str) -> bool {
        let block = Settings::of(self.state_dir).setting("tickets");
        round.story_of(key).is_some()
            && block["jira_moves"]["hand"]["subtask"] != "row"
            && LeftByHand::left(self.state_dir, conn, key).is_some()
    }

    fn hand_over(
        &self,
        conn: &Db,
        board: &dyn TicketBoard,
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
            board,
            conn,
            state_dir: self.state_dir,
        }
        .carry(story, key, &text)
        .map_err(|failure| Fail::Failed {
            status: None,
            line: failure.line,
        })
    }

    fn make(
        &self,
        conn: &mut Db,
        check: &Check,
        owing: &Owing,
        status: &str,
        columns: Option<&Columns>,
    ) -> Result<String, Fail> {
        let Check { board, round, .. } = *check;
        let Owed {
            issue: key,
            point,
            words: why,
        } = owing.owed;
        let (key, point) = (key.as_str(), *point);
        if point == "pr" || point == "hand" {
            prw_sessions::worked::Worked::of(self.state_dir).log_live(conn, board, key);
        }
        if owing.carries {
            self.hand_over(conn, board, round, key)
        } else {
            Ok(())
        }
        .and_then(|()| (Mover { board }).to_status(Slot { key, point }, status, why, columns))
    }

    pub fn reopen(&self, board: &dyn TicketBoard, key: &str) -> Result<String, crate::Error> {
        board
            .check_login()
            .map_err(|fail| crate::Error::Refused(fail.to_string()))?;
        let said = (Mover { board })
            .reopen(key)
            .map_err(|fail| crate::Error::Refused(fail.to_string()))?;
        log::action(&format!("{key}: reopen asked in chat: {}", lowered(&said)));
        Ok(said)
    }

    fn owes_one(&self, conn: &Db, key: &str) -> bool {
        let read = Read::kept(conn);
        let round = Round {
            rows: read::all(&read),
            read: &read,
            prs: Pr::by_ticket_as(conn, false),
            delivered: Pr::merged_notes(conn),
        };
        round
            .owed(self.state_dir, conn, key, Column::Merged, None)
            .len()
            <= 1
    }

    fn asked_flag(conn: &Db, key: &str, point: &str) -> Option<Value> {
        Self::flag(conn, key).filter(|flag| {
            (flag["state"] == "asked" || flag["state"] == "stuck") && flag["point"] == point
        })
    }

    pub(crate) fn carrying(conn: &Db, key: &str, point: &str) -> bool {
        Self::asked_flag(conn, key, point).is_some_and(|flag| flag["carry"] == true)
    }

    fn declined(
        &self,
        reg: &Registry,
        conn: &mut Db,
        slot: Slot<'_>,
        mut flag: Value,
    ) -> (bool, String) {
        let Slot { key, point } = slot;
        let issue = flag["issue"].as_str().unwrap_or("").to_string();
        let moving = matches!(
            Ticket::of(conn, key).step(),
            Some(Step::MovingJira | Step::YourCall)
        );
        if moving && self.owes_one(conn, key) {
            let moved = Ticket::of(conn, key).advance(
                conn,
                reg,
                StepEvent::NotNow,
                "you said not now",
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
        (true, String::new())
    }

    pub(crate) fn answer(
        &self,
        reg: &Registry,
        conn: &mut Db,
        board: &dyn TicketBoard,
        claims: &Claims<'_>,
        slot: Slot<'_>,
        yes: bool,
    ) -> (bool, String) {
        let Slot { key, point } = slot;
        let Some(mut flag) = Self::asked_flag(conn, key, point) else {
            return (false, "There is nothing to move.".into());
        };
        if !yes {
            return self.declined(reg, conn, slot, flag);
        }
        let text = |name: &str| flag[name].as_str().unwrap_or("").to_string();
        let (issue, target) = (text("issue"), text("target"));
        if let Err(fail) = board.check_login() {
            return (false, fail.to_string());
        }
        let read = Read::kept(conn);
        let columns = Columns::for_key(self.state_dir, conn, board, &read, &issue, clock::now());
        let slot = Slot { key: &issue, point };
        let moved = if flag["carry"] == true {
            let round = Round {
                rows: read::all(&read),
                read: &read,
                prs: Pr::by_ticket_as(conn, false),
                delivered: Pr::merged_notes(conn),
            };
            self.hand_over(conn, board, &round, &issue)
        } else {
            Ok(())
        }
        .and_then(|()| {
            (Mover { board }).to_status(slot, &target, "you said move", columns.as_ref())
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

    pub(crate) fn answer_in(
        &self,
        reg: &Arc<Registry>,
        lane: &impl Lane,
        board: &dyn TicketBoard,
        slot: Slot<'_>,
        yes: bool,
    ) -> Result<(bool, String), prw_sessions::Error> {
        let Slot { key, point } = slot;
        let Some(flag) = lane.read(|conn| Self::asked_flag(conn, key, point))? else {
            return Ok((false, "There is nothing to move.".into()));
        };
        if yes && flag["carry"] == true {
            return Ok((
                false,
                "A move that carries a part left by hand runs inside the writer".into(),
            ));
        }
        let owned = (
            self.state_dir.clone(),
            Arc::clone(reg),
            key.to_string(),
            point.to_string(),
        );
        if !yes {
            let (state_dir, reg, key, point) = owned;
            return lane.write(move |conn| {
                Moves {
                    state_dir: &state_dir,
                }
                .declined(
                    &reg,
                    conn,
                    Slot {
                        key: &key,
                        point: &point,
                    },
                    flag,
                )
            });
        }
        let text = |name: &str| flag[name].as_str().unwrap_or("").to_string();
        let (issue, target) = (text("issue"), text("target"));
        if let Err(fail) = board.check_login() {
            return Ok((false, fail.to_string()));
        }
        let read = lane.read(Read::kept)?;
        let columns = Columns::for_key_in(self.state_dir, lane, board, &read, &issue, clock::now());
        let slot = Slot { key: &issue, point };
        let moved = (Mover { board }).to_status(slot, &target, "you said move", columns.as_ref());
        let (state_dir, _, key, _) = owned;
        match moved {
            Ok(said) if said.starts_with(STUCK) => {
                let from = Standing::of(&read, &issue).status;
                let stuck = stuck(flag, &said, &from);
                lane.write(move |conn| Self::put(conn, &key, &stuck))?;
                Ok((true, String::new()))
            }
            Ok(said) => {
                let declined = flag["declined"].clone();
                lane.write(move |conn| {
                    if declined.as_array().is_some_and(|list| !list.is_empty()) {
                        let flag = json!({"column": flag["column"], "step": flag["step"], "state": "declined", "declined": declined});
                        Self::put(conn, &key, &flag);
                    } else {
                        Moves {
                            state_dir: &state_dir,
                        }
                        .clear(conn, &key);
                    }
                })?;
                Ok((
                    true,
                    if said.starts_with(PAST) {
                        said
                    } else {
                        String::new()
                    },
                ))
            }
            Err(fail) => Ok((
                false,
                format!(
                    "Move to {target} failed: {}",
                    fail.to_string().chars().take(200).collect::<String>()
                ),
            )),
        }
    }

    pub fn line(conn: &Db, key: &str, step: Option<Step>) -> Option<Value> {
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
