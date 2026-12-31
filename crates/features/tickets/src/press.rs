use std::sync::Arc;

use prw_action::action::TicketButton;
use prw_core::ticketboard::TicketBoard;
use prw_sessions::lane::Lane;
use prw_store::registry::Registry;
use prw_types::StateVersion;

use crate::standing::Slot;
use crate::steps::Steps;
use crate::ticketrun::TicketRun;
use crate::unblockpress::UnblockPress;
use crate::{
    Answer, AutoFix, CommentSeen, Dialog, Error, Moves, MySession, Others, Round, StoryStart,
};

pub struct Press<'a> {
    pub run: &'a TicketRun<'a>,
    pub reg: &'a Arc<Registry>,
    pub now: i64,
}

impl Press<'_> {
    pub fn run_in(
        &self,
        lane: &impl Lane,
        board: &dyn TicketBoard,
        button: TicketButton,
        version: Option<StateVersion>,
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
        let claims = run.claims();
        let state = state_dir.clone();
        let shared = Arc::clone(reg);
        match button {
            TicketButton::Start { key, full } => story.start_in(lane, key, version, full),
            TicketButton::Build(key) => story.build_it_in(lane, key, version),
            TicketButton::Mine(key) => MySession { run }.start_in(lane, reg, key, now),
            TicketButton::Unblock(key) => UnblockPress { board: board_ok }.run(key),
            TicketButton::Unclaim(key) => claims.unclaim_in(lane, reg, key, now),
            TicketButton::Auto { key, on } => {
                let key = key.to_string();
                lane.write(move |conn| AutoFix::flip(conn, &key, on))?
            }
            TicketButton::JiraMove { key, point, yes } => {
                match (Moves { state_dir }).answer_in(
                    reg,
                    lane,
                    board,
                    &claims,
                    Slot { key, point },
                    yes,
                )? {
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
            TicketButton::Steps { key, does, step } => match does {
                "give" => Steps::give_in(&claims, lane, reg, key, step, now),
                "tick" | "untick" => {
                    let (key, step, ticked) = (key.to_string(), step.to_string(), does == "tick");
                    lane.write(move |conn| {
                        Steps::tick(conn, &key, &step, ticked).map(|()| String::new())
                    })?
                }
                "done" => {
                    let key = key.to_string();
                    lane.write(move |conn| Steps::press_done(&state, conn, &key))?
                }
                other => Err(Error::Refused(format!(
                    "{other} is no step press: tick, untick, give or done"
                ))),
            },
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
        }
    }
}

#[cfg(test)]
#[path = "tests/press.rs"]
mod tests;
