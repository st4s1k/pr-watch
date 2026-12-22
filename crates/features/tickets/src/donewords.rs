use prw_core::log::OrLog;
use prw_core::ticketboard::signedout::SignedOut;
use prw_core::ticketboard::TicketBoard;
use prw_jira::{Given, Words, WordsUp};
use prw_store::store::Db;
use prw_types::failure::Failure;
use prw_types::statedir::StateDir;

use crate::localwork::LocalWork;
use crate::mover::Qa;
use crate::points::{self, Story as StoryRows};
use crate::prs::{Pr, TicketPrs};
use crate::read::{self, Read};
use crate::rules::wordsowed::{QaSeen, WordsOwed};
use crate::step::Step;
use crate::ticket::Ticket;
use crate::Error;

const NOTE: &str = "For QA";

struct Asked {
    story: String,
    last_merge: bool,
}

fn refused(why: Failure) -> Error {
    Error::Refused(why.line)
}

pub(crate) struct DoneWords<'a> {
    pub state_dir: &'a StateDir,
    pub board: Result<&'a dyn TicketBoard, SignedOut>,
    pub key: &'a str,
}

impl DoneWords<'_> {
    fn seen(&self, story: &str) -> Option<QaSeen> {
        match Qa::read(*self.board.as_ref().ok()?, story) {
            Ok(Qa::Empty(_)) => Some(QaSeen::Empty),
            Ok(Qa::Can | Qa::Cannot) => Some(QaSeen::Written),
            Err(_) => None,
        }
    }

    fn ask(&self, conn: &Db, at: Option<Step>, given: &Given) -> Result<Asked, Error> {
        let key = self.key;
        let read = Read::kept(conn);
        let rows = read::all(&read);
        let prs = Pr::by_ticket(conn);
        let delivered = LocalWork::delivered(self.state_dir, conn, &rows);
        let story = StoryRows::around(&rows, key, &prs).with_delivered(&delivered);
        let finishes = Ticket::finishes(self.state_dir);
        let last_merge = !story.has_subtasks() || story.open().is_none();
        let applies = match at {
            Some(Step::Finishing | Step::MovingJira | Step::YourCall | Step::Done) => true,
            Some(Step::Over) => TicketPrs::read(conn).delivered_in_round(conn, key),
            _ => false,
        };
        let asked = applies
            && *given == Given::Missing
            && finishes
            && last_merge
            && !points::foreign(&read).contains(story.key());
        WordsOwed {
            key,
            finishes,
            last_merge,
            qa: asked.then(|| self.seen(story.key())).flatten(),
            given,
        }
        .at_done()?;
        Ok(Asked {
            story: story.key().to_string(),
            last_merge,
        })
    }

    pub(crate) fn with(
        &self,
        conn: &mut Db,
        flag: Option<&str>,
        step: impl FnOnce(&mut Db) -> Result<String, Error>,
    ) -> Result<String, Error> {
        let key = self.key;
        let given =
            Given::read(flag, Some(NOTE), self.board.as_ref().ok().copied()).map_err(refused)?;
        let ticket = Ticket::of(conn, key);
        let at = ticket.step();
        let ending = matches!(
            at,
            Some(Step::Finishing | Step::Over | Step::MovingJira | Step::YourCall | Step::Done)
        );
        if !ending {
            if matches!(given, Given::Said(_)) {
                let word = ticket.kept_state().unwrap_or_default();
                return Err(Error::Refused(format!(
                    "{key} is in {word}: For QA goes up with its last merge"
                )));
            }
            return step(conn);
        }
        let asked = self.ask(conn, at, &given)?;
        let Given::Said(words) = given else {
            let line = step(conn)?;
            if given == Given::Nothing && asked.last_merge && Ticket::finishes(self.state_dir) {
                if let Ok(story) = WordsUp::story(conn, &asked.story) {
                    Words::mark_qa_none(conn, &story).or_log("story qa note");
                }
            }
            return Ok(line);
        };
        if !Ticket::finishes(self.state_dir) {
            let line = step(conn)?;
            return Ok(format!(
                "{line}\nFinish in Jira is off: the words were not written"
            ));
        }
        let board = match &self.board {
            Ok(board) => *board,
            Err(SignedOut::NothingSaved) => {
                return Err(Error::Refused(format!(
                    "{key}: PR Watch is not signed in to Jira, so the words cannot go up: say `--words none`"
                )));
            }
            Err(SignedOut::Unread(fail)) => {
                return Err(Error::Refused(format!(
                    "{key}: {fail}, so the words cannot go up now: say it again in a minute"
                )));
            }
        };
        let story = WordsUp::story(conn, &asked.story).map_err(refused)?;
        let line = step(conn)?;
        let up = WordsUp {
            board,
            conn,
            state_dir: self.state_dir,
        };
        let said = up.give(&story, &words).map_err(refused)?;
        Ok(format!("{line}\n{said}"))
    }
}
