use prw_core::claimed;
use prw_core::keep;
use prw_core::store::Connection;
use prw_core::wire::{refused, Failure, Reply};
use serde_json::{json, Value};

use crate::comment::OWN;
use crate::{failure, Tracker, Word};

pub(crate) struct Writer<'a> {
    pub tracker: &'a dyn Tracker,
    pub conn: &'a Connection,
}

impl Writer<'_> {
    pub(crate) fn put(&self, story: &str, id: &str, body: &Value) -> Result<(), Failure> {
        self.tracker
            .edit_comment(story, id, &json!({"body": body}))
            .map_err(failure)?;
        keep::Keep::on(self.conn).note_put(OWN, &format!("{story} {id}"), "1")
    }
}

pub(crate) struct Status<'a> {
    pub tracker: &'a dyn Tracker,
    pub conn: &'a Connection,
    pub dry_run: bool,
}

impl Status<'_> {
    pub(crate) fn edit(
        &self,
        key: &str,
        change: impl FnOnce(&Value) -> Result<Vec<Value>, Failure>,
    ) -> Reply {
        let (tracker, conn) = (self.tracker, self.conn);
        let story = claimed::Claims(conn)
            .story_of(key)
            .unwrap_or_else(|| key.to_string());
        let found = tracker.status_comment(&story).map_err(failure)?;
        let Some(comment) = found else {
            return Err(refused(format!(
                "{story} has no status comment yet: post it with `prw jira comment` first"
            )));
        };
        let id = comment["id"].as_str().unwrap_or_default();
        let body = json!({"type": "doc", "version": 1, "content": change(&comment["body"])?});
        if self.dry_run {
            return Ok(format!("{}\n", Word::pretty(&body)));
        }
        Writer { tracker, conn }.put(&story, id, &body)?;
        Ok(format!(
            "200 {id} {}/browse/{story}?focusedCommentId={id}\n",
            tracker.site()
        ))
    }
}

#[cfg(test)]
#[path = "tests/status.rs"]
mod tests;
