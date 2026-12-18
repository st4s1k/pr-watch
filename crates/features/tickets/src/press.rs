use std::sync::Arc;

use prw_action::action::TicketButton;
use prw_core::ticketboard::TicketBoard;
use prw_sessions::lane::Lane;
use prw_store::registry::Registry;
use prw_store::store::Db;
use serde_json::Value;

use crate::standing::Slot;
use crate::steps::Steps;
use crate::ticketrun::TicketRun;
use crate::{
    Answer, AutoFix, CommentSeen, Dialog, Error, Moves, MySession, Others, Round, StoryStart,
};

pub struct Press<'a> {
    pub run: &'a TicketRun<'a>,
    pub reg: &'a Arc<Registry>,
    pub now: i64,
}

impl Press<'_> {
    pub fn whole(conn: &Db, button: &TicketButton) -> bool {
        match button {
            TicketButton::Mine(_) | TicketButton::Unclaim(_) => true,
            TicketButton::Steps { does, .. } => *does == "give",
            TicketButton::JiraMove { key, point, yes } => *yes && Moves::carrying(conn, key, point),
            TicketButton::Start { .. }
            | TicketButton::Build(_)
            | TicketButton::Auto { .. }
            | TicketButton::Answer { .. }
            | TicketButton::Mark { .. }
            | TicketButton::Choose { .. }
            | TicketButton::Decision { .. }
            | TicketButton::Stop(_)
            | TicketButton::Resume(_)
            | TicketButton::CommentSeen(_)
            | TicketButton::Question { .. }
            | TicketButton::QuestionDismiss { .. } => false,
        }
    }

    pub fn run_whole(
        &self,
        conn: &mut Db,
        board: &dyn TicketBoard,
        button: &TicketButton,
    ) -> Result<String, Error> {
        let Self { reg, now, .. } = *self;
        let board_ok = board.signed_in().then_some(board);
        let run = &TicketRun {
            jira: board_ok,
            ..*self.run
        };
        let state_dir = run.state_dir;
        let claims = run.claims();
        match *button {
            TicketButton::Mine(key) => MySession { run }.start(reg, conn, key, now),
            TicketButton::JiraMove { key, point, yes } => {
                match (Moves { state_dir }).answer(
                    reg,
                    conn,
                    board,
                    &claims,
                    Slot { key, point },
                    yes,
                ) {
                    (true, line) => Ok(line),
                    (false, line) => Err(Error::Refused(line)),
                }
            }
            TicketButton::Unclaim(key) => claims.unclaim(reg, conn, key, now),
            TicketButton::Steps {
                key,
                does: "give",
                step,
            } => Steps::give(&claims, reg, conn, key, step, now),
            TicketButton::Start { key, .. }
            | TicketButton::Build(key)
            | TicketButton::Auto { key, .. }
            | TicketButton::Answer { key, .. }
            | TicketButton::Mark { key, .. }
            | TicketButton::Choose { key, .. }
            | TicketButton::Decision { key, .. }
            | TicketButton::Stop(key)
            | TicketButton::Resume(key)
            | TicketButton::CommentSeen(key)
            | TicketButton::Steps { key, .. }
            | TicketButton::Question { key, .. }
            | TicketButton::QuestionDismiss { key, .. } => Err(Error::Refused(format!(
                "{key}: this press does not run inside the writer"
            ))),
        }
    }

    pub fn run_in(
        &self,
        lane: &impl Lane,
        board: &dyn TicketBoard,
        button: TicketButton,
        version: &Value,
    ) -> Result<String, Error> {
        let Self { reg, now, .. } = *self;
        let board_ok = board.signed_in().then_some(board);
        let run = &TicketRun {
            jira: board_ok,
            ..*self.run
        };
        let TicketRun {
            state_dir,
            sessions,
            ..
        } = *run;
        let story = StoryStart { run, reg, now };
        let state = state_dir.clone();
        let shared = Arc::clone(reg);
        match button {
            TicketButton::Start { key, full } => story.start_in(lane, key, version, full),
            TicketButton::Build(key) => story.build_it_in(lane, key, version),
            TicketButton::Auto { key, on } => {
                let key = key.to_string();
                lane.write(move |conn| AutoFix::flip(conn, &key, on))?
            }
            TicketButton::JiraMove { key, point, yes } => {
                match (Moves { state_dir }).answer_in(reg, lane, board, Slot { key, point }, yes)? {
                    (true, line) => Ok(line),
                    (false, line) => Err(Error::Refused(line)),
                }
            }
            TicketButton::Answer { key, text } => {
                Answer { key, text }.send_in(reg, lane, run, version, now)
            }
            TicketButton::Mark { key, marks } => Round::press_in(reg, lane, run, key, &marks, now),
            TicketButton::Choose { key, asked } => Dialog::choose_in(sessions, lane, key, &asked),
            TicketButton::Decision { key, text, link } => {
                let (key, text, link) = (key.to_string(), text.to_string(), link.to_string());
                lane.write(move |conn| Others { key: &key }.decision(conn, &text, &link, now))?
            }
            TicketButton::Stop(key) => story.stop_in(lane, key, version),
            TicketButton::Resume(key) => run.resume_in(reg, lane, key, version, now),
            TicketButton::CommentSeen(key) => {
                let key = key.to_string();
                lane.write(move |conn| {
                    CommentSeen {
                        reg: &shared,
                        key: &key,
                        now,
                    }
                    .press(conn)
                    .map(|()| String::new())
                })?
            }
            TicketButton::Steps { key, does, step } => {
                let (key, step, ticked) = (key.to_string(), step.to_string(), does == "tick");
                match does {
                    "tick" | "untick" => lane.write(move |conn| {
                        Steps::tick(conn, &key, &step, ticked).map(|()| String::new())
                    })?,
                    "done" => lane.write(move |conn| Steps::press_done(&state, conn, &key))?,
                    "give" => Err(Error::Refused(format!(
                        "{key}: giving a step runs inside the writer"
                    ))),
                    other => Err(Error::Refused(format!(
                        "{other} is no step press: tick, untick, give or done"
                    ))),
                }
            }
            TicketButton::Question {
                key,
                id,
                text,
                link,
            } => Others { key }.answer_in(lane, run, id, text, link, now),
            TicketButton::QuestionDismiss { key, id } => {
                let (key, id) = (key.to_string(), id.to_string());
                lane.write(move |conn| Others::dismiss(conn, &key, &id))?
            }
            TicketButton::Mine(key) | TicketButton::Unclaim(key) => Err(Error::Refused(format!(
                "{key}: this press runs inside the writer"
            ))),
        }
    }
}

#[cfg(test)]
#[path = "tests/press.rs"]
mod tests;
