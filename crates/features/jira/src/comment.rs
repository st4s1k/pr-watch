use prw_core::githost::GitHost;
use prw_core::jira::adf;
use prw_core::ticketboard::richtext::RichText;
use prw_core::ticketboard::TicketBoard;
use prw_store::{keep, store};
use prw_types::failure::{usage, Failure, Reply};
use prw_types::statedir::StateDir;
use prw_types::TicketKey;
use serde_json::{json, Value};

use crate::byhand::ByHand;
use crate::mention::Mentions;
use crate::qa::Qa;
use crate::states::StatusTable;
use crate::status::Status;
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

    fn posted_already(&self, key: &TicketKey, body: &Value) -> Result<Option<String>, Failure> {
        let me = self.board.me().map_err(failure)?;
        let words = adf::plain(body);
        Ok(self
            .board
            .comments(key)
            .map_err(failure)?
            .into_iter()
            .find(|one| {
                me.account_id
                    .as_ref()
                    .is_some_and(|me_id| one.author.account_id.as_ref() == Some(me_id))
                    && one.text().trim() == words.trim()
            })
            .map(|one| one.id))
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
        if update.is_none() {
            if let Some(id) = self.posted_already(&key, &body)? {
                return Ok(format!(
                    "Already there {id} {}/browse/{key}?focusedCommentId={id}\n",
                    self.board.site()
                ));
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
        let conn = store::open(&self.state_dir.db()).map_err(usage)?;
        keep::Keep::on(&conn).note_put(OWN, &format!("{key} {id}"), "1")?;
        let thread = said
            .parent_id
            .as_deref()
            .map_or(String::new(), |parent| format!(" in thread {parent}"));
        Ok(format!(
            "200 {id} {}/browse/{key}?focusedCommentId={id}{thread}\n",
            self.board.site()
        ))
    }
}

#[cfg(test)]
#[path = "tests/comment.rs"]
mod tests;
