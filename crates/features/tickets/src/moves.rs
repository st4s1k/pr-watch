use std::collections::HashSet;
use std::sync::Arc;

use prw_core::config::Settings;
use prw_core::jira::Fail;
use prw_core::log::{self, OrLog};
use prw_core::table::Who;
use prw_core::ticketboard::TicketBoard;
use prw_pr::pictureshelf::PictureShelf;
use prw_sessions::lane::Lane;
use prw_store::claimed::story_in;
use prw_store::keep;
use prw_store::registry::Registry;
use prw_store::store::Db;
use prw_types::clock;
use prw_types::statedir::StateDir;
use serde_json::Value;

use crate::claims::Claims;
use crate::columns::Columns;
use crate::event::StepEvent;
use crate::lefthand::LeftByHand;
use crate::localwork::LocalWork;
use crate::mover::{Mover, Qa};
use crate::prs::Pr;
use crate::read::{self, Read};
use crate::rules::moves::{
    before, lowered, Fact, Known, Left, Need, Owing, Row, Settle, Turn, Turned,
};
use crate::rules::movesdue::{
    AnswerCheck, AnswerOutcome, CarryCheck, DeclineAction, DeclineCheck, DoneHand, Due, DuePlan,
    LeftAction, LeftCheck, MoveLine, MoveRow,
};
use crate::rules::standin::StandInInput;
use crate::standing::{source, Owed, Round, Slot, Standing, KIND};
use crate::step::{Column, Step};
use crate::steps::Steps;
use crate::storyrows::StoryRows;
use crate::storywait::Wait;
use crate::ticket::Ticket;
use crate::unread::Unread;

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

fn failed(failure: prw_types::failure::Failure) -> Fail {
    Fail::Failed {
        status: None,
        line: failure.line,
    }
}

fn story_status<'a>(wanted: &'a [(&'static str, Row)]) -> Option<&'a str> {
    wanted
        .iter()
        .find(|(name, _)| *name == "story")
        .and_then(|(_, (status, _))| status.as_deref())
}

struct MoveRead<'a> {
    read: &'a Value,
    now: i64,
    shelf: &'a prw_pr::pictureshelf::PictureShelf,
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
        self.recover_from(key, Self::flag(conn, key).as_ref());
        Self::forget(conn, key);
    }

    fn recover_from(&self, key: &str, flag: Option<&Value>) {
        if flag.is_some_and(|flag| flag["error"] == true) {
            prw_errors::Record::recovered(self.state_dir, &source(key));
        }
    }

    fn forget(conn: &Db, key: &str) {
        keep::Keep::on(conn)
            .note_del(KIND, key)
            .or_log("ticket move flag");
    }

    fn put_unless_answered(
        conn: &mut Db,
        key: &str,
        kept: Option<&Value>,
        flag: Option<&Value>,
    ) -> bool {
        let written = Db::write_step_in(
            conn,
            |conn| conn,
            |conn| -> Result<bool, prw_store::store::SqlError> {
                if Self::flag(conn, key).as_ref() != kept {
                    return Ok(false);
                }
                match flag {
                    Some(flag) => Self::put(conn, key, flag),
                    None => Self::forget(conn, key),
                }
                Ok(true)
            },
        );
        written.as_ref().or_log("ticket move flag");
        written.unwrap_or(false)
    }

    fn due<'r>(
        &self,
        conn: &Db,
        round: &'r Round,
        target: Option<&str>,
        shelf: &PictureShelf,
    ) -> Vec<Due<'r>> {
        let rows = self.move_rows(conn, round, shelf);
        DuePlan {
            rows: &rows,
            target,
        }
        .due()
    }

    fn move_rows<'r>(&self, conn: &Db, round: &'r Round, shelf: &PictureShelf) -> Vec<MoveRow<'r>> {
        let theirs = &round.rows.foreign;
        let steps = Ticket::with_steps(conn, &round.rows.all);
        round
            .rows
            .all
            .iter()
            .filter_map(|row| {
                let key = row["key"].as_str()?;
                let owes = row["mine"] == true
                    && !theirs.contains(key)
                    && !story_in(row).is_some_and(|story| theirs.contains(story));
                let step = steps.get(key).and_then(Ticket::step);
                let finished = round.finished(key);
                let done_check = DuePlan::needs_left_by_hand(step, owes, finished);
                let story = round.story_of(key);
                let compared = step == Some(Step::Done) && finished && story.is_some();
                Some(MoveRow {
                    key,
                    owes,
                    step,
                    finished,
                    story,
                    hand: DoneHand {
                        left: done_check && LeftByHand::left(self.state_dir, conn, key).is_some(),
                        pressed: done_check && Steps::pressed(conn, key),
                    },
                    status: row["status"].as_str().unwrap_or(""),
                    merged_at: compared
                        .then(|| round.prs.get(key))
                        .flatten()
                        .and_then(|prs| Pr::newest_merge_on(conn, shelf, prs)),
                })
            })
            .collect()
    }

    pub fn follow_on(
        &self,
        reg: &Registry,
        conn: &mut Db,
        run: &crate::ticketrun::TicketRun<'_>,
        read: &Value,
        now: i64,
        shelf: &prw_pr::pictureshelf::PictureShelf,
    ) -> Vec<String> {
        let Some(board) = run.jira else {
            return Vec::new();
        };
        let claims = run.claims();
        self.follow_with_claims(reg, conn, board, &claims, &MoveRead { read, now, shelf })
    }

    fn round<'r>(
        &self,
        conn: &Db,
        read: &'r Value,
        shelf: &PictureShelf,
    ) -> Result<Round<'r>, Unread> {
        let rows = StoryRows::of(read);
        let delivered = LocalWork::delivered_checked(self.state_dir, conn, &rows.all)
            .map_err(|why| Unread::PullRequests(why.into()))?;
        let prs = Pr::by_ticket_as_checked_on(conn, shelf, false).map_err(Unread::PullRequests)?;
        Ok(Round::new(rows, prs, delivered))
    }

    fn follow_with_claims(
        &self,
        reg: &Registry,
        conn: &mut Db,
        board: &dyn TicketBoard,
        claims: &Claims<'_>,
        input: &MoveRead<'_>,
    ) -> Vec<String> {
        let MoveRead { read, now, shelf } = *input;
        let Some(round) = Unread::or_waits(self.round(conn, read, shelf), "moving tickets in Jira")
        else {
            return Vec::new();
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
        let due = self.due(conn, &round, story_status(&wanted), shelf);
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
            ..
        } = *due;
        let kept = Self::flag(conn, key);
        let before = before(kept.as_ref(), column);
        let target = story_status(check.wanted);
        let mut owed = if owes {
            check.round.owed(self.state_dir, conn, key, column, target)
        } else {
            Vec::new()
        };
        owed.retain(|one| due.keeps_owed(one));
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
        if !Self::put_unless_answered(conn, key, kept.as_ref(), settled.flag.as_ref()) {
            return lines;
        }
        if settled.recovered {
            prw_errors::Record::recovered(self.state_dir, &source(key));
        }
        if settled.flag.is_none() {
            self.recover_from(key, kept.as_ref());
        }
        if let Some(Left { hand_at, closed }) = settled.left {
            lines.extend(self.left(reg, conn, check, key, hand_at.as_deref(), closed));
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
        hand_at: Option<&str>,
        closed: bool,
    ) -> Option<String> {
        let at = check.round.standing(key);
        match (LeftCheck {
            closed,
            done_in_jira: at.category == read::DONE,
            hand_at,
            jira_status: &at.status,
        }
        .decide())
        {
            LeftAction::Clear => {
                LeftByHand::clear(check.claims, reg, conn, key, check.now);
                None
            }
            LeftAction::Keep(status) => {
                let left = LeftByHand {
                    state_dir: self.state_dir,
                    key,
                    prs: check.round.prs.get(key).map_or(&[], Vec::as_slice),
                };
                left.keep(check.claims, reg, conn, &status, check.now)
            }
        }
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
        let at = check.round.standing(&one.issue);
        let standin = (one.point == "merge")
            .then(|| check.round.story_of(&one.issue))
            .flatten()
            .map(|story| StandInInput {
                finish_in_jira: Ticket::finishes(self.state_dir),
                story_yours: check.round.yours(story),
                teammates: check.round.teammates(story),
                own: check.round.own_subtasks(conn, story),
                story_at: check.round.standing(story),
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
                    round.rows.data,
                    issue,
                    now,
                ));
            }
            Need::Way(target) => {
                known.way = Some((Mover { board }).way(issue, &target));
            }
            Need::Wait => {
                let wait = if owing.owed.point == "merge" {
                    round.story_of(issue).and_then(|story| {
                        Wait::own_of(
                            self.state_dir,
                            conn,
                            check.claims.run.reads,
                            &round.rows.all,
                            story,
                            now,
                        )
                    })
                } else {
                    Wait::of(
                        self.state_dir,
                        conn,
                        check.claims.run.reads,
                        round.rows.data,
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
        CarryCheck {
            finished: round.finished(key),
            story: round.story_of(key).filter(|_| !round.blocked(key)),
            subtask_is_row: block["jira_moves"]["hand"]["subtask"] == "row",
            has_left_by_hand: LeftByHand::left(self.state_dir, conn, key).is_some(),
        }
        .carries()
    }

    fn hand_over(
        &self,
        conn: &Db,
        board: &dyn TicketBoard,
        round: &Round,
        key: &str,
    ) -> Result<(), Fail> {
        match self.handed(conn, board, round, key)? {
            Some(own) => prw_jira::ByHand::keep_own(conn, &own).map_err(failed),
            None => Ok(()),
        }
    }

    fn handed(
        &self,
        conn: &Db,
        board: &dyn TicketBoard,
        round: &Round,
        key: &str,
    ) -> Result<Option<String>, Fail> {
        if !self.carries(conn, round, key) {
            return Ok(None);
        }
        let (Some(story), Some(text)) = (
            round.story_of(key),
            LeftByHand::left(self.state_dir, conn, key),
        ) else {
            return Ok(None);
        };
        prw_jira::ByHand {
            board,
            conn,
            state_dir: self.state_dir,
        }
        .carry(story, key, &text)
        .map_err(failed)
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
        let rows = StoryRows::of(&read);
        let delivered = LocalWork::delivered(self.state_dir, conn, &rows.all);
        let round = Round::new(rows, Pr::by_ticket_as(conn, false), delivered);
        round
            .owed(self.state_dir, conn, key, Column::Merged, None)
            .len()
            <= 1
    }

    fn asked_flag(conn: &Db, key: &str, point: &str) -> Option<Value> {
        Self::flag(conn, key).filter(|flag| DeclineCheck::asked_flag(flag, point))
    }

    fn declined(
        &self,
        reg: &Registry,
        conn: &mut Db,
        slot: Slot<'_>,
        flag: &Value,
    ) -> (bool, String) {
        let Slot { key, point } = slot;
        match (DeclineCheck {
            step: Ticket::of(conn, key).step(),
            owes_one: self.owes_one(conn, key),
            point,
            flag,
        }
        .decide())
        {
            DeclineAction::NotNow => {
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
                (true, String::new())
            }
            DeclineAction::MarkDeclined(next) => {
                Self::put(conn, key, &next);
                (true, String::new())
            }
        }
    }

    pub(crate) fn answer_in(
        &self,
        reg: &Arc<Registry>,
        lane: &impl Lane,
        board: &dyn TicketBoard,
        claims: &Claims<'_>,
        slot: Slot<'_>,
        yes: bool,
    ) -> Result<(bool, String), prw_sessions::Error> {
        let Slot { key, point } = slot;
        let Some(flag) = lane.read(|conn| Self::asked_flag(conn, key, point))? else {
            return Ok((false, "There is nothing to move.".into()));
        };
        let carry = flag["carry"] == true;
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
                    &flag,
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
        let handed = if carry {
            lane.read(|conn| {
                let rows = StoryRows::of(&read);
                let delivered = LocalWork::delivered(self.state_dir, conn, &rows.all);
                let round = Round::new(rows, Pr::by_ticket_as(conn, false), delivered);
                self.handed(conn, board, &round, &issue)
            })?
        } else {
            Ok(None)
        };
        let moved = match handed {
            Ok(own) => {
                if let Some(own) = own {
                    lane.write(move |conn| prw_jira::ByHand::keep_own(conn, &own))?
                        .or_log("own comment note");
                }
                (Mover { board }).to_status(slot, &target, "you said move", columns.as_ref())
            }
            Err(fail) => Err(fail),
        };
        let (state_dir, reg, key, _) = owned;
        let from_status = Standing::of(&read, &issue).status;
        match (AnswerCheck {
            flag: &flag,
            from_status: &from_status,
            target: &target,
            carry,
        }
        .decide(&moved))
        {
            AnswerOutcome::Stuck(stuck_flag) => {
                lane.write(move |conn| Self::put(conn, &key, &stuck_flag))?;
                Ok((true, String::new()))
            }
            AnswerOutcome::Moved {
                clear_left,
                kept,
                reply,
            } => {
                if clear_left {
                    LeftByHand::clear_in(claims, lane, &reg, &key, clock::now());
                }
                lane.write(move |conn| {
                    if let Some(flag) = kept {
                        Self::put(conn, &key, &flag);
                    } else {
                        Moves {
                            state_dir: &state_dir,
                        }
                        .clear(conn, &key);
                    }
                })?;
                Ok((true, reply))
            }
            AnswerOutcome::Failed(msg) => Ok((false, msg)),
        }
    }

    pub fn line(conn: &Db, key: &str, step: Option<Step>) -> Option<Value> {
        let flag = Self::flag(conn, key)?;
        MoveLine::of(&flag, step)
    }

    #[cfg(test)]
    pub fn follow(
        &self,
        reg: &Registry,
        conn: &mut Db,
        board: &dyn TicketBoard,
        claims: &Claims<'_>,
        read: &Value,
        now: i64,
    ) -> Vec<String> {
        let shelf = prw_pr::pictureshelf::PictureShelf::new();
        self.follow_with_claims(
            reg,
            conn,
            board,
            claims,
            &MoveRead {
                read,
                now,
                shelf: &shelf,
            },
        )
    }
}

#[cfg(test)]
#[path = "tests/moves.rs"]
mod tests;
