use prw_core::githost::GitHost;
use prw_core::jira::adf;
use prw_core::jira::ticket::Comment as Said;
use prw_core::ticketboard::richtext::RichText;
use prw_core::ticketboard::TicketBoard;
use prw_store::store::Db;
use prw_store::{keep, store};
use prw_types::failure::{usage, Failure, Reply};
use prw_types::statedir::StateDir;
use prw_types::TicketKey;
use serde_json::{json, Value};

use crate::byhand::ByHand;
use crate::mention::Mentions;
use crate::merge::Merge;
use crate::own::OwnComments;
use crate::qa::Qa;
use crate::states::StatusTable;
use crate::status::{Status, Writer};
use crate::wiki::Wiki;
use crate::{failure, Word};

pub const OWN: &str = "jira-own";

pub(crate) struct Comment<'a> {
    board: &'a dyn TicketBoard,
    state_dir: &'a StateDir,
    key: &'a str,
    update: Option<&'a str>,
    reply_to: Option<&'a str>,
    dry_run: bool,
}

impl Comment<'_> {
    pub(crate) fn run(word: &Word, key: &str, file: &str) -> Reply {
        let args = word.args();
        let text = Wiki::read(file)?;
        let reads = word.reads();
        let (update, reply_to) = (args.flag("--update"), args.flag("--reply-to"));
        let body = Self::draft(&text, reads, update.is_none() && reply_to.is_none());
        let dry_run = args.has("--dry-run");
        if dry_run && reply_to.is_none() && !Mentions::asked(&body) {
            return Ok(format!("{}\n", Word::pretty(&body)));
        }
        let board = word.open_board()?;
        Comment {
            board,
            state_dir: word.state_dir(),
            key,
            update,
            reply_to,
            dry_run,
        }
        .send(body)
    }

    fn draft(markdown: &str, reads: Option<&dyn GitHost>, first: bool) -> Value {
        let mut body = adf::to_adf(&StatusTable::of(markdown, reads).filled());
        if first {
            Qa::first(&mut body);
        }
        body
    }

    fn thread_root(&self, key: &TicketKey, id: &str) -> Result<i64, Failure> {
        let target = self.board.comment_by_id(key, id).map_err(failure)?;
        target
            .parent_id
            .as_deref()
            .and_then(|text| text.parse().ok())
            .or_else(|| target.id.parse().ok())
            .ok_or_else(|| usage(format!("Jira did not say which comment {id} is")))
    }

    fn link(&self, key: &TicketKey, id: &str) -> String {
        format!(
            "{id} {}/browse/{key}?focusedCommentId={id}",
            self.board.site()
        )
    }

    fn there_already(
        &self,
        conn: &Db,
        key: &TicketKey,
        body: &Value,
        parent_id: Option<i64>,
    ) -> Result<Option<String>, Failure> {
        let me = self.board.me().map_err(failure)?.account_id;
        let there = self.board.comments(key).map_err(failure)?;
        let words = adf::plain(body);
        let parent = parent_id.map(|id| id.to_string());
        let same = there.iter().find(|one| {
            me.is_some()
                && one.author.account_id == me
                && one.parent_id == parent
                && one.text().trim() == words.trim()
        });
        if let Some(one) = same {
            return Ok(Some(format!("Already there {}\n", self.link(key, &one.id))));
        }
        if self.reply_to.is_some() || !OwnComments::is_status(body) {
            return Ok(None);
        }
        let me = me.as_ref().map_or("", prw_types::AccountId::as_str);
        let own = OwnComments::of(conn, me);
        let Some(status) = own.status(&there) else {
            return Ok(None);
        };
        self.put_into_status(conn, key, status, body).map(Some)
    }

    fn put_into_status(&self, conn: &Db, key: &TicketKey, status: &Said, body: &Value) -> Reply {
        let nodes = |body: &Value| body["content"].as_array().cloned().unwrap_or_default();
        let (old, new) = (nodes(&status.body), nodes(body));
        let merged = Merge {
            old: &old,
            new: &new,
        }
        .nodes();
        if merged != old {
            let body = json!({"type": "doc", "version": 1, "content": merged});
            Writer {
                board: self.board,
                conn,
            }
            .put(key, &status.id, &body)?;
        }
        Ok(format!("200 {}\n", self.link(key, &status.id)))
    }

    fn send(&self, mut body: Value) -> Reply {
        let (key, update) = (self.key.parse::<TicketKey>()?, self.update);
        Mentions::of(self.board).fill(&mut body)?;
        let parent_id = self
            .reply_to
            .map(|target| self.thread_root(&key, target))
            .transpose()?;
        if self.dry_run {
            let payload = json!({"body": body, "parentId": parent_id});
            return Ok(format!(
                "{}\n",
                Word::pretty(if parent_id.is_some() { &payload } else { &body })
            ));
        }
        let _turn = Status::turn(self.state_dir)?;
        let conn = store::open(&self.state_dir.db()).map_err(usage)?;
        if update.is_none() {
            if let Some(said) = self.there_already(&conn, &key, &body, parent_id)? {
                return Ok(said);
            }
        }
        if let Some(id) = update {
            let old = self.board.comment_by_id(&key, id).map_err(failure)?;
            ByHand::kept(&old.body, &mut body);
        }
        let body = RichText::from(body);
        let said = match update {
            Some(id) => self.board.edit_comment(&key, id, &body),
            None => self.board.add_comment(&key, &body, parent_id),
        }
        .map_err(failure)?;
        let id = if said.id.is_empty() {
            update.unwrap_or_default().to_string()
        } else {
            said.id
        };
        keep::Keep::on(&conn).note_put(OWN, &format!("{key} {id}"), "1")?;
        let thread = said
            .parent_id
            .as_deref()
            .map_or(String::new(), |parent| format!(" in thread {parent}"));
        Ok(format!("200 {}{thread}\n", self.link(&key, &id)))
    }
}

#[cfg(test)]
#[path = "tests/comment.rs"]
mod tests;
