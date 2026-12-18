use prw_core::jira::adf;
use prw_core::ticketboard::TicketBoard;
use prw_store::keep::Keep;
use prw_store::store::Db;
use prw_types::failure::Failure;
use prw_types::statedir::StateDir;
use prw_types::TicketKey;
use serde_json::{json, Value};

use crate::failure;
use crate::issue::Issue;
use crate::qa::HEADING;
use crate::section::Section;
use crate::status::{Status, Writer};

const MARK: &str = "By hand (";
const CARRIED: &str = "jira-by-hand-carried";

pub struct ByHand<'a> {
    pub board: &'a dyn TicketBoard,
    pub conn: &'a Db,
    pub state_dir: &'a StateDir,
}

impl ByHand<'_> {
    pub(crate) fn is_line(node: &Value) -> bool {
        node["type"] == "paragraph" && adf::plain(node).starts_with(MARK)
    }

    fn line(key: &str, text: &str) -> Value {
        let said = format!("{MARK}{key}): {text}");
        json!({"type": "paragraph", "content": [{"type": "text", "text": said}]})
    }

    pub fn carry(&self, story: &str, key: &str, text: &str) -> Result<Option<String>, Failure> {
        let kept = Keep::on(self.conn);
        if kept.note_get(CARRIED, key)?.as_deref() == Some(text) {
            return Ok(None);
        }
        let story_key: TicketKey = story.parse()?;
        if Issue::status_comment_on(self.board, &story_key)
            .map_err(failure)?
            .is_none()
        {
            return Ok(None);
        }
        let status = Status {
            board: self.board,
            conn: self.conn,
            state_dir: self.state_dir,
            dry_run: false,
        };
        let own = status.sent(story, |doc| {
            Ok(Self::with_line(doc, &Self::line(key, text)))
        })?;
        kept.note_put(CARRIED, key, text)?;
        Ok(Some(own))
    }

    pub fn keep_own(conn: &Db, own: &str) -> Result<(), Failure> {
        Writer::keep(conn, own)
    }

    pub(crate) fn kept(old: &Value, body: &mut Value) {
        let lines: Vec<Value> = old["content"]
            .as_array()
            .map(|nodes| {
                nodes
                    .iter()
                    .filter(|node| Self::is_line(node))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        for added in &lines {
            body["content"] = Value::Array(Self::with_line(body, added));
        }
    }

    fn with_line(doc: &Value, added: &Value) -> Vec<Value> {
        let mut nodes = doc["content"].as_array().cloned().unwrap_or_default();
        if let Some(part) = (Section { name: HEADING }).bounds(&nodes) {
            if !nodes[part.clone()].contains(added) {
                nodes.insert(part.end, added.clone());
            }
        } else {
            nodes.extend(
                adf::to_adf(&format!("#### {HEADING}"))["content"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default(),
            );
            nodes.push(added.clone());
        }
        nodes
    }
}

#[cfg(test)]
#[path = "tests/byhand.rs"]
mod tests;
