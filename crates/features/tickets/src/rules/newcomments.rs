use prw_core::jira::ticket::Comment;
use prw_core::state::{Event, State};
use prw_core::table::Who;
use prw_types::AccountId;
use serde_json::{json, Value};

use crate::decision::{Action, Change, Decision, Move};
use crate::newcomment::{CommentEvent, NewComment, KEPT, PRINT};

#[derive(Debug, PartialEq)]
pub enum DueAction {
    InitPrint(Value),
    Skip,
    Fetch,
}

pub struct DueComment<'a> {
    pub updated: &'a str,
    pub print: Option<&'a Value>,
    pub now: i64,
}

impl DueComment<'_> {
    pub fn decide(&self) -> DueAction {
        let Some(print) = self.print else {
            return DueAction::InitPrint(json!({"updated": self.updated, "since": self.now}));
        };
        if print["updated"] == self.updated {
            DueAction::Skip
        } else {
            DueAction::Fetch
        }
    }
}

pub struct LeftComments<'a> {
    pub waiting_new: &'a [&'a str],
    pub yours: &'a [&'a str],
}

impl LeftComments<'_> {
    pub fn keys_to_clear(&self) -> Vec<String> {
        self.waiting_new
            .iter()
            .filter(|key| !self.yours.iter().any(|mine| mine == *key))
            .map(|key| (*key).to_string())
            .collect()
    }
}

pub struct CommentLine;

impl CommentLine {
    pub fn of(comment: &Value, reminded: &str) -> Value {
        let who = comment["who"].as_str().unwrap_or("Someone");
        let words = if comment["asks"] == true {
            "asks you"
        } else {
            "commented"
        };
        json!({
            "kind": "comment",
            "tone": "you",
            "text": format!("{who} {words}"),
            "href": comment["url"],
            "reminded": reminded,
        })
    }
}

pub struct Seen<'a> {
    pub key: &'a str,
    pub updated: &'a str,
    pub print: &'a Value,
    pub state: Option<NewComment>,
    pub version: i64,
    pub comments: &'a [&'a Comment],
    pub me: Option<&'a AccountId>,
    pub site: &'a str,
    pub now: i64,
}

fn created(comment: &Comment) -> i64 {
    prw_jira::time(&comment.created).unwrap_or(0)
}

impl Seen<'_> {
    fn by_me(&self, comment: &Comment) -> bool {
        self.me
            .is_some_and(|me| comment.author.account_id.as_ref() == Some(me))
    }

    fn newest(&self, since: i64, mine: bool) -> Option<&Comment> {
        self.comments
            .iter()
            .copied()
            .filter(|one| self.by_me(one) == mine && created(one) > since)
            .max_by_key(|one| created(one))
    }

    fn kept(&self, comment: &Comment) -> Value {
        let who = if comment.author.display_name.is_empty() {
            "Someone"
        } else {
            &comment.author.display_name
        };
        json!({
            "id": comment.id,
            "who": who,
            "url": format!("{}/browse/{}?focusedCommentId={}", self.site, self.key, comment.id),
            "at": created(comment),
            "asks": self.me.is_some_and(|me| comment.mentions(me)),
            "text": comment.text().trim()
        })
    }

    fn moved(&self, event: CommentEvent) -> Change {
        Change::Move(Move {
            tbl: NewComment::TABLE,
            key: self.key.to_string(),
            event: event.word(),
            by: Who::Check,
            why: "a comment on its ticket".into(),
            job_kind: None,
            read: self.version,
        })
    }

    fn note(&self, kind: &'static str, value: Value) -> Change {
        Change::Note {
            kind,
            key: self.key.to_string(),
            value,
        }
    }

    pub fn decide(&self) -> Decision {
        let key = self.key;
        let since = self.print["since"].as_i64().unwrap_or(self.now);
        let theirs = self.newest(since, false);
        let yours = self.newest(since, true);
        let mut decision = Decision::default();
        let mut moved_to = since;
        match (yours, theirs) {
            (Some(mine), newer) if newer.is_none_or(|theirs| created(mine) > created(theirs)) => {
                if self.state == Some(NewComment::New) {
                    decision.changes.push(self.moved(CommentEvent::Answer));
                    decision.actions.push(Action::Say(format!(
                        "{key}: your answer cleared the new comment"
                    )));
                }
                moved_to = created(mine);
            }
            (_, Some(theirs)) => {
                decision.changes.push(self.note(KEPT, self.kept(theirs)));
                if self.state != Some(NewComment::New) {
                    decision.changes.push(self.moved(CommentEvent::Comment));
                    let who = if theirs.author.display_name.is_empty() {
                        "someone"
                    } else {
                        &theirs.author.display_name
                    };
                    decision
                        .actions
                        .push(Action::Say(format!("{key}: a new comment of {who}")));
                }
            }
            _ => {}
        }
        decision
            .changes
            .push(self.note(PRINT, json!({"updated": self.updated, "since": moved_to})));
        decision
    }
}

#[cfg(test)]
#[path = "tests/newcomments.rs"]
mod tests;
