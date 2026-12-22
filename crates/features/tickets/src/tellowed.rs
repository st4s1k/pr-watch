use prw_core::cli::Cli;
use prw_core::log::OrLog;
use prw_pr::pictureshelf::PictureShelf;
use prw_store::keep;
use prw_store::store::Db;
use serde_json::Value;

use crate::heard::Heard;
use crate::localwork::LocalWork;
use crate::points::Story as StoryRows;
use crate::prs::{self, Pr, TicketPrs};
use crate::read::{self, Read};
use crate::rules::owedword::{OwedOutcome, OwedWord};
use crate::ticket::{merged_word, Hearer, Ticket};
use crate::ticketrun::{TicketRun, YOURS_AGAIN};
use crate::Error;

pub(crate) struct TellOwed<'a> {
    pub run: &'a TicketRun<'a>,
}

impl TellOwed<'_> {
    fn clear(conn: &Db, key: &str, word: OwedWord) {
        keep::Keep::on(conn)
            .note_del(word.note(), key)
            .or_log("owed word note");
    }

    pub(crate) fn all(&self, conn: &Db, rows: &[&Value]) -> Vec<String> {
        let mut lines = Vec::new();
        for word in OwedWord::ALL {
            let owed = keep::Keep::on(conn).notes(word.note()).unwrap_or_default();
            for (key, _) in owed {
                match Ticket::read(conn, &key) {
                    Ok(ticket) if ticket.step() != Some(word.owed_at()) => {
                        Self::clear(conn, &key, word);
                    }
                    Ok(_) if !word.only_while_yours() || read::yours(rows, &key) => {
                        lines.extend(self.one(conn, &key, word).map(OwedOutcome::line));
                    }
                    Ok(_) => {}
                    Err(why) => lines.push(word.on_unread_step(&key, &why).line()),
                }
            }
        }
        lines
    }

    pub(crate) fn one(&self, conn: &Db, key: &str, word: OwedWord) -> Option<OwedOutcome> {
        let heard = match word {
            OwedWord::Finish => self.finish(conn, key),
            OwedWord::YoursAgain => self.yours_again(conn, key),
            OwedWord::PlanAgain => self.tell_live(conn, key, word, YOURS_AGAIN),
        };
        let outcome = match heard {
            Ok(heard) => word.on_heard(key, &heard?),
            Err(why) => OwedOutcome::not_told(key, &why.to_string()),
        };
        if outcome.told() {
            Self::clear(conn, key, word);
        }
        Some(outcome)
    }

    fn finish(&self, conn: &Db, key: &str) -> Result<Option<Heard>, Error> {
        let ticket = Ticket::of(conn, key);
        if !ticket.told(conn, self.run.state_dir)? {
            return Ok(None);
        }
        let read = Read::kept_checked(conn)?;
        let rows = read::all(&read);
        let prs = Pr::by_ticket(conn);
        let delivered = LocalWork::delivered(self.run.state_dir, conn, &rows);
        let story = StoryRows::around(&rows, key, &prs).with_delivered(&delivered);
        let cli = ticket.merged_hearer(conn)?.map_or(Cli::Claude, Hearer::cli);
        let word = merged_word(key, &Pr::merged_number(conn, key), &story, cli);
        self.run.tell_merged(conn, key, &word).map(Some)
    }

    fn yours_again(&self, conn: &Db, key: &str) -> Result<Option<Heard>, Error> {
        let prs = TicketPrs::read_checked_on(conn, &PictureShelf::new())?.of_round(conn, key);
        let Some(pr) = prs::open(&prs) else {
            Self::clear(conn, key, OwedWord::YoursAgain);
            return Ok(None);
        };
        let text = format!(
            "Go on: the ticket is yours to work on again. Its PR #{} is open.",
            pr.number
        );
        self.tell_live(conn, key, OwedWord::YoursAgain, &text)
    }

    fn tell_live(
        &self,
        conn: &Db,
        key: &str,
        word: OwedWord,
        text: &str,
    ) -> Result<Option<Heard>, Error> {
        let Some(session) = Ticket::of(conn, key).sessions(conn)?.pop() else {
            Self::clear(conn, key, word);
            return Ok(None);
        };
        self.run.tell_session(conn, &session, text).map(Some)
    }
}
