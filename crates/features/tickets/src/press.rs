use prw_core::action::TicketButton;
use prw_core::jira::Fail;
use prw_core::jirarest::JiraRest;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::table::Registry;
use serde_json::Value;

use crate::ticket::Ticket;
use crate::{
    Answer, AutoFix, Claims, CommentSeen, Dialog, Error, Moves, MySession, Others, Round,
    StoryStart,
};

pub struct Press<'a> {
    pub state_dir: &'a StateDir,
    pub reg: &'a Registry,
    pub now: i64,
}

impl Press<'_> {
    pub fn run(
        &self,
        conn: &mut Connection,
        jira: Result<&dyn JiraRest, &Fail>,
        button: TicketButton,
        version: &Value,
    ) -> Result<String, Error> {
        let Self {
            state_dir,
            reg,
            now,
        } = *self;
        let story = StoryStart {
            state_dir,
            reg,
            now,
        };
        match button {
            TicketButton::Start { key, full } => story.start(conn, key, version, full),
            TicketButton::Build(key) => story.build_it(conn, key, version),
            TicketButton::Mine(key) => MySession { state_dir }.start(reg, conn, key, now),
            TicketButton::Auto { key, on } => AutoFix::flip(conn, key, on),
            TicketButton::JiraMove { key, point, yes } => {
                match (Moves { state_dir }).answer(reg, conn, jira, key, point, yes) {
                    (true, line) => Ok(line),
                    (false, line) => Err(Error::Refused(line)),
                }
            }
            TicketButton::Answer { key, text } => {
                Answer { key, text }.send(state_dir, reg, conn, version, now)
            }
            TicketButton::Mark { key, marks } => {
                Round::press(state_dir, reg, conn, key, &marks, now)
            }
            TicketButton::Choose { key, asked } => Dialog::choose(state_dir, conn, key, &asked),
            TicketButton::Unclaim(key) => Claims::unclaim(state_dir, reg, conn, key, now),
            TicketButton::Decision { key, text, link } => {
                Others { key }.decision(conn, text, link, now)
            }
            TicketButton::Stop(key) => story.stop(conn, key, version),
            TicketButton::Resume(key) => {
                Ticket::of(conn, key).resume(state_dir, reg, conn, version, now)
            }
            TicketButton::CommentSeen(key) => CommentSeen { reg, key, now }
                .press(conn)
                .map(|()| String::new()),
            TicketButton::Question {
                key,
                id,
                text,
                link,
            } => Others { key }.answer(state_dir, conn, id, text, link, now),
        }
    }
}

#[cfg(test)]
#[path = "tests/press.rs"]
mod tests;
