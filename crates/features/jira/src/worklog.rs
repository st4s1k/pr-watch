use prw_core::jira::{WorklogEntry as Entry, Wrote};
use prw_core::ticketboard::TicketBoard;
use prw_types::clock;
use prw_types::failure::{usage, Failure, Reply};
use prw_types::TicketKey;

use crate::create::unwrap;
use crate::mention::Mentions;
use crate::{failure, Word};

const UNIT: [(char, i64); 3] = [('h', 3600), ('m', 60), ('s', 1)];
const SHAPE: &str = "the time is written 90m, 1h 30m or a number of seconds";

pub(crate) struct Worklog<'a> {
    board: &'a dyn TicketBoard,
    key: &'a str,
    seconds: i64,
}

impl Worklog<'_> {
    fn seconds_of(text: &str) -> Result<i64, Failure> {
        let wrong = || usage(format!("{text:?} is not a time: {SHAPE}"));
        let words: Vec<&str> = text.split_whitespace().collect();
        let parts: Vec<i64> = match words.as_slice() {
            [] => return Err(wrong()),
            [only] if only.bytes().all(|b| b.is_ascii_digit()) => {
                vec![only.parse().map_err(|_| wrong())?]
            }
            _ => words
                .iter()
                .map(|word| {
                    let (number, per) = UNIT
                        .iter()
                        .find_map(|(name, per)| {
                            word.strip_suffix(*name).map(|number| (number, per))
                        })
                        .ok_or_else(wrong)?;
                    Ok(number.parse::<i64>().map_err(|_| wrong())? * per)
                })
                .collect::<Result<_, Failure>>()?,
        };
        let total: i64 = parts.iter().sum();
        if total < 1 {
            return Err(wrong());
        }
        Ok(total)
    }

    pub(crate) fn run(word: &Word, key: &str, time: &str) -> Reply {
        let args = word.args();
        let seconds = Self::seconds_of(time)?;
        let now = clock::now();
        let began = match args.flag("--started") {
            Some(at) => clock::parse(at).ok_or_else(|| {
                usage(format!(
                    "{at:?} is not a time: write it 2026-11-04T09:00:00Z"
                ))
            })?,
            None => now - seconds,
        };
        let comment = unwrap(args.flag("--comment").unwrap_or_default());
        let work = Entry::with_text(seconds, began, &comment);
        let dry_run = args.has("--dry-run");
        if dry_run && !Mentions::asked(&work.comment) {
            return Ok(work.preview(key));
        }
        let board = word.open_board()?;
        Worklog {
            board,
            key,
            seconds,
        }
        .send(work, dry_run)
    }

    fn send(&self, mut work: Entry, dry_run: bool) -> Reply {
        let (key, seconds) = (self.key.parse::<TicketKey>()?, self.seconds);
        if !work.comment.is_null() {
            Mentions::of(self.board).fill(&mut work.comment)?;
        }
        if dry_run {
            return Ok(work.preview(key.as_str()));
        }
        Ok(match self.board.log_work(&key, &work).map_err(failure)? {
            Wrote::Posted(id) => format!("200 {id} {seconds}s on {key}\n"),
            Wrote::AlreadyThere(id) => format!("Already there {id} {seconds}s on {key}\n"),
        })
    }
}

#[cfg(test)]
#[path = "tests/worklog.rs"]
mod tests;
