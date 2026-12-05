use prw_core::github::Github;
use prw_core::jira::adf;
use prw_core::prreads::PrReads;
use prw_core::statedir::StateDir;
use prw_core::wire::{usage, Failure, Reply};
use prw_core::{keep, store};
use serde_json::{json, Value};

use crate::byhand::ByHand;
use crate::mention::Mentions;
use crate::qa::Qa;
use crate::states::StatusTable;
use crate::wiki::Wiki;
use crate::{failure, JiraTracker, Tracker, Word};

pub const OWN: &str = "jira-own";

pub(crate) struct Comment<'a> {
    tracker: &'a dyn Tracker,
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
        let github = Github::find().ok();
        let reads = github.as_ref().map(|github| github as &dyn PrReads);
        let (update, reply_to) = (args.flag("--update"), args.flag("--reply-to"));
        let body = Self::draft(&text, reads, update.is_none() && reply_to.is_none());
        let dry_run = args.has("--dry-run");
        if dry_run && reply_to.is_none() && !Mentions::asked(&body) {
            return Ok(format!("{}\n", Word::pretty(&body)));
        }
        let jira = word.open()?;
        Comment {
            tracker: &JiraTracker::of(&jira),
            state_dir: word.state_dir(),
            key,
            update,
            reply_to,
            dry_run,
        }
        .send(body)
    }

    fn draft(markdown: &str, reads: Option<&dyn PrReads>, first: bool) -> Value {
        let mut body = adf::to_adf(&StatusTable::of(markdown, reads).filled());
        if first {
            Qa::first(&mut body);
        }
        body
    }

    fn thread_root(&self, id: &str) -> Result<i64, Failure> {
        let target = self.tracker.comment_by_id(self.key, id).map_err(failure)?;
        let number = |value: &Value| {
            value
                .as_str()
                .and_then(|text| text.parse().ok())
                .or_else(|| value.as_i64())
        };
        number(&target["parentId"])
            .or_else(|| number(&target["id"]))
            .ok_or_else(|| usage(format!("Jira did not say which comment {id} is")))
    }

    fn posted_already(&self, body: &Value) -> Result<Option<String>, Failure> {
        let me = self.tracker.myself().map_err(failure)?;
        let words = adf::plain(body);
        Ok(self
            .tracker
            .comments(self.key)
            .map_err(failure)?
            .iter()
            .find(|one| {
                one["author"]["accountId"] == me["accountId"]
                    && adf::plain(&one["body"]).trim() == words.trim()
            })
            .and_then(|one| one["id"].as_str().map(String::from)))
    }

    fn send(&self, mut body: Value) -> Reply {
        let (key, update) = (self.key, self.update);
        Mentions::of(self.tracker).fill(&mut body)?;
        let mut payload = json!({"body": body});
        if let Some(target) = self.reply_to {
            payload["parentId"] = json!(self.thread_root(target)?);
        }
        if self.dry_run {
            return Ok(format!(
                "{}\n",
                Word::pretty(if self.reply_to.is_some() {
                    &payload
                } else {
                    &body
                })
            ));
        }
        if update.is_none() {
            if let Some(id) = self.posted_already(&body)? {
                return Ok(format!(
                    "Already there {id} {}/browse/{key}?focusedCommentId={id}\n",
                    self.tracker.site()
                ));
            }
        }
        if let Some(id) = update {
            let old = self.tracker.comment_by_id(key, id).map_err(failure)?;
            ByHand::kept(&old["body"], &mut payload["body"]);
        }
        let said = match update {
            Some(id) => self.tracker.edit_comment(key, id, &payload),
            None => self.tracker.comment(key, &payload),
        }
        .map_err(failure)?;
        let id = said["id"]
            .as_str()
            .map(String::from)
            .or_else(|| update.map(String::from))
            .unwrap_or_default();
        let conn = store::open(&self.state_dir.db()).map_err(usage)?;
        keep::Keep::on(&conn).note_put(OWN, &format!("{key} {id}"), "1")?;
        let thread = said["parentId"]
            .as_str()
            .map_or(String::new(), |parent| format!(" in thread {parent}"));
        Ok(format!(
            "200 {id} {}/browse/{key}?focusedCommentId={id}{thread}\n",
            self.tracker.site()
        ))
    }
}

#[cfg(test)]
#[path = "tests/comment.rs"]
mod tests;
