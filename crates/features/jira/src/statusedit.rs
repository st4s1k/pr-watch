use prw_core::filelock::FileLock;
use prw_core::log::OrLog;
use prw_core::ticketboard::richtext::RichText;
use prw_core::ticketboard::TicketBoard;
use prw_store::keep;
use prw_store::store::Db;
use prw_types::failure::usage;
use prw_types::statedir::StateDir;
use prw_types::TicketKey;
use serde_json::{json, Value};

use crate::comment::OWN;
use crate::drawn::Drawn;
use crate::own::OwnComments;
use crate::unwritten::Unwritten;

pub struct StatusEdit<'a> {
    pub board: &'a dyn TicketBoard,
    pub conn: &'a Db,
    pub state_dir: &'a StateDir,
}

impl StatusEdit<'_> {
    pub fn draw(
        &self,
        story: &TicketKey,
        me: &str,
        change: impl FnOnce(&[Value]) -> Option<Vec<Value>>,
        first: impl FnOnce() -> Option<Vec<Value>>,
    ) -> Result<Drawn, Unwritten> {
        let turn = FileLock::try_take(&self.state_dir.comment_lock()).map_err(usage)?;
        let Some(_turn) = turn else {
            return Ok(Drawn::Busy);
        };
        let own = OwnComments::of(self.conn, me);
        let comments = self.board.comments(story)?;
        let Some(comment) = own.status(&comments) else {
            let missing = own.nobodys(&comments).then(first).flatten();
            let Some(nodes) = missing else {
                return Ok(Drawn::NoComment);
            };
            let posted = self
                .board
                .add_comment(story, &Self::body(&nodes), None)
                .map_err(Unwritten::by_the_write)?;
            self.keep(story, &posted.id);
            return Ok(Drawn::Posted);
        };
        let nodes = comment.body["content"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let Some(drawn) = change(&nodes) else {
            return Ok(Drawn::Same);
        };
        self.board
            .edit_comment_quietly(story, &comment.id, &Self::body(&drawn))
            .map_err(Unwritten::by_the_write)?;
        self.keep(story, &comment.id);
        Ok(Drawn::Edited)
    }

    fn body(nodes: &[Value]) -> RichText {
        RichText::from(json!({"type": "doc", "version": 1, "content": nodes}))
    }

    fn keep(&self, story: &TicketKey, id: &str) {
        keep::Keep::on(self.conn)
            .note_put(OWN, &format!("{story} {id}"), "1")
            .or_log("own comment note");
    }
}

#[cfg(test)]
#[path = "tests/statusedit.rs"]
mod tests;
