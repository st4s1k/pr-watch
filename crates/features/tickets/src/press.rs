use prw_action::action::TicketButton;
use prw_core::cli::provider::Provider;
use prw_core::git::Git;
use prw_core::githost::GitHost;
use prw_core::notifier::Notifier;
use prw_core::programs::Programs;
use prw_core::sessions::Sessions;
use prw_core::ticketboard::TicketBoard;
use prw_store::registry::Registry;
use prw_store::store::Db;
use prw_types::statedir::StateDir;
use serde_json::Value;

use crate::standing::Slot;
use crate::steps::Steps;
use crate::ticketrun::TicketRun;
use crate::{
    Answer, AutoFix, Claims, CommentSeen, Dialog, Error, Moves, MySession, Others, Round,
    StoryStart,
};

pub struct Press<'a> {
    pub state_dir: &'a StateDir,
    pub sessions: &'a dyn Sessions,
    pub programs: &'a dyn Programs,
    pub claude: &'a dyn Provider,
    pub notifier: &'a dyn Notifier,
    pub git: Option<&'a dyn Git>,
    pub branches: Option<&'a dyn GitHost>,
    pub reads: Option<&'a dyn GitHost>,
    pub reg: &'a Registry,
    pub now: i64,
}

impl Press<'_> {
    pub fn run(
        &self,
        conn: &mut Db,
        board: &dyn TicketBoard,
        button: TicketButton,
        version: &Value,
    ) -> Result<String, Error> {
        let Self {
            state_dir,
            sessions,
            programs,
            claude,
            notifier,
            git,
            branches,
            reads,
            reg,
            now,
        } = *self;
        let board_ok = board.signed_in().then_some(board);
        let run = TicketRun {
            state_dir,
            sessions,
            programs,
            claude,
            notifier,
            jira: board_ok,
            git,
            branches,
            reads,
        };
        let story = StoryStart {
            state_dir,
            sessions,
            programs,
            claude,
            notifier,
            jira: board_ok,
            git,
            branches,
            reads,
            reg,
            now,
        };
        let claims = Claims {
            state_dir,
            sessions,
            programs,
            claude,
            notifier,
            jira: board_ok,
            git,
            branches,
            reads,
        };
        match button {
            TicketButton::Start { key, full } => story.start(conn, key, version, full),
            TicketButton::Build(key) => story.build_it(conn, key, version),
            TicketButton::Mine(key) => MySession {
                state_dir,
                sessions,
                programs,
                claude,
                notifier,
                jira: board_ok,
                git,
                branches,
                reads,
            }
            .start(reg, conn, key, now),
            TicketButton::Auto { key, on } => AutoFix::flip(conn, key, on),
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
            TicketButton::Answer { key, text } => {
                Answer { key, text }.send(reg, conn, &run, version, now)
            }
            TicketButton::Mark { key, marks } => Round::press(reg, conn, &run, key, &marks, now),
            TicketButton::Choose { key, asked } => Dialog::choose(sessions, conn, key, &asked),
            TicketButton::Unclaim(key) => claims.unclaim(reg, conn, key, now),
            TicketButton::Decision { key, text, link } => {
                Others { key }.decision(conn, text, link, now)
            }
            TicketButton::Stop(key) => story.stop(conn, key, version),
            TicketButton::Resume(key) => run.resume(reg, conn, key, version, now),
            TicketButton::CommentSeen(key) => CommentSeen { reg, key, now }
                .press(conn)
                .map(|()| String::new()),
            TicketButton::Steps { key, does, step } => match does {
                "tick" | "untick" => {
                    Steps::tick(conn, key, step, does == "tick").map(|()| String::new())
                }
                "give" => Steps::give(&claims, reg, conn, key, step, now),
                "done" => Steps::press_done(state_dir, conn, key),
                other => Err(Error::Refused(format!(
                    "{other} is no step press: tick, untick, give or done"
                ))),
            },
            TicketButton::Question {
                key,
                id,
                text,
                link,
            } => Others { key }.answer(conn, &run, id, text, link, now),
            TicketButton::QuestionDismiss { key, id } => Others::dismiss(conn, key, id),
        }
    }
}

#[cfg(test)]
#[path = "tests/press.rs"]
mod tests;
