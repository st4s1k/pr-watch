//! `prw jira comment <KEY> <file> [--update <id>] [--reply-to <id>] [--dry-run]`: a small markdown file posted (or
//! edited in place) as a comment in Atlassian document format. A status comment's State column is read from GitHub
//! first (states.rs); a first post's For QA is `NOT_YET`, whatever the session wrote (qa.rs). Each comment posted or edited is kept as a (key, id) row, so the private review's ticket-change
//! check skips PR Watch's own comments.
use std::fs;

use prw_core::jira::{adf, Jira};
use prw_core::wire::{usage, Failure, Reply};
use prw_core::{keep, store};
use serde_json::{json, Value};

use crate::mention::Mentions;
use crate::qa::Qa;
use crate::states::StatusTable;
use crate::{failure, Issue, Word};

pub const OWN: &str = "jira-own";

/// A markdown file posted, or edited in place, as a comment on one issue.
pub(crate) struct Comment<'a> {
    pub key: &'a str,
    pub file: &'a str,
}

impl Comment<'_> {
    /// Jira threads comments one level deep: a reply goes under the thread's first comment.
    fn thread_root(&self, jira: &Jira, id: &str) -> Result<i64, Failure> {
        let key = self.key;
        let target = jira
            .get(&format!("/rest/api/3/issue/{key}/comment/{id}"))
            .map_err(failure)?;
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

    /// The id of a comment of yours on `key` with the same words as `body`: a repeat posts nothing.
    fn posted_already(&self, jira: &Jira, body: &Value) -> Result<Option<String>, Failure> {
        let me = jira.get("/rest/api/3/myself").map_err(failure)?;
        let words = adf::plain(body);
        Ok(Issue::of(jira, self.key)
            .comments()
            .map_err(failure)?
            .iter()
            .find(|one| {
                one["author"]["accountId"] == me["accountId"]
                    && adf::plain(&one["body"]).trim() == words.trim()
            })
            .and_then(|one| one["id"].as_str().map(String::from)))
    }

    pub(crate) fn run(self, word: &Word) -> Reply {
        let (key, file, args) = (self.key, self.file, word.args());
        let text = fs::read_to_string(file).map_err(|why| usage(format!("{file}: {why}")))?;
        let mut body = adf::to_adf(&StatusTable::of(&text).filled());
        let (update, reply_to) = (args.flag("--update"), args.flag("--reply-to"));
        if update.is_none() && reply_to.is_none() {
            Qa::first(&mut body);
        }
        if args.has("--dry-run") && reply_to.is_none() && !Mentions::asked(&body) {
            return Ok(format!("{}\n", Word::pretty(&body)));
        }
        let jira = word.open()?;
        Mentions::of(&jira).fill(&mut body)?;
        let mut payload = json!({"body": body});
        if let Some(target) = reply_to {
            payload["parentId"] = json!(self.thread_root(&jira, target)?);
        }
        if args.has("--dry-run") {
            return Ok(format!(
                "{}\n",
                Word::pretty(if reply_to.is_some() { &payload } else { &body })
            ));
        }
        if update.is_none() {
            if let Some(id) = self.posted_already(&jira, &body)? {
                return Ok(format!(
                    "Already there {id} {}/browse/{key}?focusedCommentId={id}\n",
                    jira.site()
                ));
            }
        }
        let path = format!(
            "/rest/api/3/issue/{key}/comment{}",
            update.map_or(String::new(), |id| format!("/{id}"))
        );
        let said = if update.is_some() {
            jira.put(&path, &payload)
        } else {
            jira.post(&path, &payload)
        }
        .map_err(failure)?;
        let id = said["id"]
            .as_str()
            .map(String::from)
            .or_else(|| update.map(String::from))
            .unwrap_or_default();
        let conn = store::open(&word.state_dir().db()).map_err(usage)?;
        keep::Keep::on(&conn).note_put(OWN, &format!("{key} {id}"), "1")?;
        let thread = said["parentId"]
            .as_str()
            .map_or(String::new(), |parent| format!(" in thread {parent}"));
        Ok(format!(
            "200 {id} {}/browse/{key}?focusedCommentId={id}{thread}\n",
            jira.site()
        ))
    }
}
