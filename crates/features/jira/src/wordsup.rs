use prw_core::filelock::FileLock;
use prw_core::ticketboard::TicketBoard;
use prw_store::claimed::Claims;
use prw_store::store::Db;
use prw_types::failure::{usage, Failure};
use prw_types::statedir::StateDir;
use prw_types::{AccountId, TicketKey};
use serde_json::json;

use crate::own::OwnComments;
use crate::refusedat::RefusedAt;
use crate::refusedgiven::RefusedGiven;
use crate::status::{Status, Writer};
use crate::unwritten::{Cause, Unwritten};
use crate::words::{Taken, Words};

pub struct WordsUp<'a> {
    pub board: &'a dyn TicketBoard,
    pub conn: &'a Db,
    pub state_dir: &'a StateDir,
}

impl WordsUp<'_> {
    pub fn story(conn: &Db, key: &str) -> Result<TicketKey, Failure> {
        let ticket: TicketKey = key.parse()?;
        Ok(Claims(conn).story_of(&ticket).unwrap_or(ticket))
    }

    pub fn give(&self, story: &TicketKey, words: &Words) -> Result<String, Failure> {
        let Taken { now, replaced } = words.keep(self.conn, story)?;
        let said = match self.put(story) {
            Ok(Some(link)) => format!("status comment: {link}"),
            Ok(None) => format!(
                "{story} has no status comment of yours yet: the words wait, and PR Watch puts them in once it is there"
            ),
            Err(Unwritten {
                cause: Cause::WordsRefused,
                failure,
            }) => {
                let why = failure.line;
                let said = format!(
                    "Jira refused these words: {}. Give them again with other words: they are not sent again as they are",
                    why.trim_end_matches('.')
                );
                RefusedGiven {
                    at: RefusedAt::now(""),
                    words: now,
                    why,
                }
                .put(self.conn, story);
                said
            }
            Err(why) => format!(
                "the words are kept and the next check puts them in: {}",
                why.failure.line
            ),
        };
        Ok(if replaced.is_empty() {
            said
        } else {
            format!(
                "{said}\nThey take the place of the earlier words Jira refused: {}",
                replaced.headings()
            )
        })
    }

    fn put(&self, story: &TicketKey) -> Result<Option<String>, Unwritten> {
        let me = self.board.me()?.account_id;
        let _turn = Status::turn(self.state_dir)?;
        self.write(story, me.as_ref().map_or("", AccountId::as_str))
    }

    pub fn try_put(&self, story: &TicketKey, me: &str) -> Result<Option<String>, Unwritten> {
        let turn = FileLock::try_take(&self.state_dir.comment_lock()).map_err(usage)?;
        match turn {
            Some(_turn) => self.write(story, me),
            None => Ok(None),
        }
    }

    fn write(&self, story: &TicketKey, me: &str) -> Result<Option<String>, Unwritten> {
        let Self { board, conn, .. } = *self;
        let words = Words::read(conn, story)?;
        if words.is_empty() {
            return Ok(None);
        }
        let comments = board.comments(story)?;
        let own = OwnComments::of(conn, me);
        let Some(status) = own.status(&comments) else {
            return Ok(None);
        };
        let old = status.body["content"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let new = words.apply(&old);
        if new != old {
            let body = json!({"type": "doc", "version": 1, "content": new});
            Writer { board, conn }.put(story, &status.id, &body)?;
        }
        if words.for_qa() {
            Words::mark_qa_written(conn, story)?;
        }
        words.forget(conn, story)?;
        Ok(Some(format!(
            "{}/browse/{story}?focusedCommentId={}",
            board.site(),
            status.id
        )))
    }
}

#[cfg(test)]
#[path = "tests/wordsup.rs"]
mod tests;
