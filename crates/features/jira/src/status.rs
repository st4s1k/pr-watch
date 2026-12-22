use prw_core::filelock::FileLock;
use prw_core::ticketboard::richtext::RichText;
use prw_core::ticketboard::TicketBoard;
use prw_store::claimed;
use prw_store::keep;
use prw_store::store::Db;
use prw_types::failure::{refused, usage, Failure, Reply};
use prw_types::statedir::StateDir;
use prw_types::{AccountId, TicketKey};
use serde_json::{json, Value};

use crate::comment::OWN;
use crate::own::OwnComments;
use crate::unwritten::Unwritten;
use crate::{failure, Word};

pub(crate) struct Writer<'a> {
    pub board: &'a dyn TicketBoard,
    pub conn: &'a Db,
}

impl Writer<'_> {
    pub(crate) fn put(&self, story: &TicketKey, id: &str, body: &Value) -> Result<(), Unwritten> {
        let own = Self::send(self.board, story, id, body)?;
        Ok(Self::keep(self.conn, &own)?)
    }

    fn send(
        board: &dyn TicketBoard,
        story: &TicketKey,
        id: &str,
        body: &Value,
    ) -> Result<String, Unwritten> {
        board
            .edit_comment(story, id, &RichText::from(body.clone()))
            .map_err(Unwritten::by_the_write)?;
        Ok(Self::own(story, id))
    }

    fn own(story: &TicketKey, id: &str) -> String {
        format!("{story} {id}")
    }

    pub(crate) fn keep(conn: &Db, own: &str) -> Result<(), Failure> {
        keep::Keep::on(conn).note_put(OWN, own, "1")
    }
}

struct Change {
    id: String,
    body: Value,
    same: bool,
}

pub(crate) struct Status<'a> {
    pub board: &'a dyn TicketBoard,
    pub conn: &'a Db,
    pub state_dir: &'a StateDir,
    pub dry_run: bool,
}

impl Status<'_> {
    pub(crate) fn turn(state_dir: &StateDir) -> Result<FileLock, Failure> {
        FileLock::wait(&state_dir.comment_lock()).map_err(|why| usage(why.to_string()))
    }

    pub(crate) fn edit(
        &self,
        key: &str,
        change: impl FnOnce(&Value) -> Result<Vec<Value>, Failure>,
    ) -> Reply {
        let _turn = if self.dry_run {
            None
        } else {
            Some(Self::turn(self.state_dir)?)
        };
        let (board, conn) = (self.board, self.conn);
        let story = self.story(key)?;
        let Some(Change { id, body, same }) = self.changed(&story, change)? else {
            return Err(refused(format!(
                "{story} has no status comment yet: post it with `ticket-workflow jira comment` first"
            )));
        };
        if self.dry_run {
            return Ok(format!("{}\n", Word::pretty(&body)));
        }
        if !same {
            Writer { board, conn }.put(&story, &id, &body)?;
        }
        Ok(format!(
            "200 {id} {}/browse/{story}?focusedCommentId={id}\n",
            board.site()
        ))
    }

    pub(crate) fn sent(
        &self,
        key: &str,
        change: impl FnOnce(&Value) -> Result<Vec<Value>, Failure>,
    ) -> Result<Option<String>, Failure> {
        let _turn = Self::turn(self.state_dir)?;
        let story = self.story(key)?;
        let Some(Change { id, body, same }) = self.changed(&story, change)? else {
            return Ok(None);
        };
        if same {
            return Ok(Some(Writer::own(&story, &id)));
        }
        Ok(Some(Writer::send(self.board, &story, &id, &body)?))
    }

    fn story(&self, key: &str) -> Result<TicketKey, Failure> {
        let ticket: TicketKey = key.parse()?;
        Ok(claimed::Claims(self.conn)
            .story_of(&ticket)
            .unwrap_or(ticket))
    }

    fn changed(
        &self,
        story: &TicketKey,
        change: impl FnOnce(&Value) -> Result<Vec<Value>, Failure>,
    ) -> Result<Option<Change>, Failure> {
        let comments = self.board.comments(story).map_err(failure)?;
        let me = self.board.me().map_err(failure)?.account_id;
        let me = me.as_ref().map_or("", AccountId::as_str);
        let Some(comment) = OwnComments::of(self.conn, me).status(&comments) else {
            return Ok(None);
        };
        let body = json!({"type": "doc", "version": 1, "content": change(&comment.body)?});
        let same = body == comment.body;
        Ok(Some(Change {
            id: comment.id.clone(),
            body,
            same,
        }))
    }
}

#[cfg(test)]
#[path = "tests/status.rs"]
mod tests;
