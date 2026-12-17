use prw_core::filelock::FileLock;
use prw_core::ticketboard::richtext::RichText;
use prw_core::ticketboard::TicketBoard;
use prw_store::claimed;
use prw_store::keep;
use prw_store::store::Db;
use prw_types::failure::{refused, usage, Failure, Reply};
use prw_types::statedir::StateDir;
use prw_types::TicketKey;
use serde_json::{json, Value};

use crate::comment::OWN;
use crate::issue::Issue;
use crate::{failure, Word};

pub(crate) struct Writer<'a> {
    pub board: &'a dyn TicketBoard,
    pub conn: &'a Db,
}

impl Writer<'_> {
    pub(crate) fn put(&self, story: &TicketKey, id: &str, body: &Value) -> Result<(), Failure> {
        self.board
            .edit_comment(story, id, &RichText::from(body.clone()))
            .map_err(failure)?;
        keep::Keep::on(self.conn).note_put(OWN, &format!("{story} {id}"), "1")
    }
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
        let ticket: TicketKey = key.parse()?;
        let story = claimed::Claims(conn).story_of(&ticket).unwrap_or(ticket);
        let found = Issue::status_comment_on(board, &story).map_err(failure)?;
        let Some(comment) = found else {
            return Err(refused(format!(
                "{story} has no status comment yet: post it with `ticket-workflow jira comment` first"
            )));
        };
        let id = &comment.id;
        let body = json!({"type": "doc", "version": 1, "content": change(&comment.body)?});
        if self.dry_run {
            return Ok(format!("{}\n", Word::pretty(&body)));
        }
        Writer { board, conn }.put(&story, id, &body)?;
        Ok(format!(
            "200 {id} {}/browse/{story}?focusedCommentId={id}\n",
            board.site()
        ))
    }
}

#[cfg(test)]
#[path = "tests/status.rs"]
mod tests;
