use crate::newcomment::{CommentEvent, NewComment, KEPT, PRINT};
use prw_core::jira::ticket::Comment;
use prw_core::state::State;
use prw_core::table::{Registry, Who};
use prw_core::ticketboard::TicketBoard;
use prw_jira::OwnComments;
use prw_store::door::KeyState;
use prw_store::store::Connection;
use prw_types::TicketKey;
use serde_json::{json, Value};

pub struct NewComments<'a> {
    pub board: &'a dyn TicketBoard,
    pub data: &'a Value,
    pub now: i64,
}

fn by(comment: &Comment, account: Option<&prw_types::AccountId>) -> bool {
    account.is_some_and(|me| comment.author.account_id.as_ref() == Some(me))
}

fn created(comment: &Comment) -> i64 {
    prw_jira::time(&comment.created).unwrap_or(0)
}

impl NewComments<'_> {
    fn newest<'c>(found: impl Iterator<Item = &'c Comment>) -> Option<&'c Comment> {
        found.max_by_key(|one| created(one))
    }

    fn kept(&self, key: &str, comment: &Comment, me: Option<&prw_types::AccountId>) -> Value {
        let who = if comment.author.display_name.is_empty() {
            "Someone"
        } else {
            &comment.author.display_name
        };
        json!({
            "id": comment.id,
            "who": who,
            "url": format!("{}/browse/{key}?focusedCommentId={}", self.board.site(), comment.id),
            "at": created(comment),
            "asks": me.is_some_and(|me| comment.mentions(me)),
            "text": comment.text().trim()
        })
    }

    fn due(&self, conn: &mut Connection, key: &str, updated: &str) -> Option<TicketKey> {
        let Some(print) = NewComment::note(conn, PRINT, key) else {
            NewComment::put(
                conn,
                PRINT,
                key,
                &json!({"updated": updated, "since": self.now}),
            );
            return None;
        };
        if print["updated"] == updated {
            return None;
        }
        key.parse().ok()
    }

    fn one(
        &self,
        reg: &Registry,
        conn: &mut Connection,
        key: &str,
        updated: &str,
        found: &[Comment],
        own: &OwnComments,
    ) -> Option<String> {
        let since = NewComment::note(conn, PRINT, key)?["since"]
            .as_i64()
            .unwrap_or(self.now);
        let me = self.data["meId"]
            .as_str()
            .and_then(|id| id.parse::<prw_types::AccountId>().ok());
        let others = found.iter().filter(|one| !own.is_own(one));
        let theirs = Self::newest(
            others
                .clone()
                .filter(|one| !by(one, me.as_ref()) && created(one) > since),
        );
        let yours = Self::newest(others.filter(|one| by(one, me.as_ref()) && created(one) > since));
        let mut said = None;
        let mut moved_to = since;
        let machine = NewComment::of(conn, key);
        let state = machine.state();
        match (yours, theirs) {
            (Some(mine), newer) if newer.is_none_or(|theirs| created(mine) > created(theirs)) => {
                if state == Some(NewComment::New) {
                    let sent = machine.advance(CommentEvent::Answer, Who::Check);
                    NewComment::send(sent, reg, conn, self.now).ok()?;
                    said = Some(format!("{key}: your answer cleared the new comment"));
                }
                moved_to = created(mine);
            }
            (_, Some(theirs)) => {
                NewComment::put(conn, KEPT, key, &self.kept(key, theirs, me.as_ref()));
                if state != Some(NewComment::New) {
                    let sent = machine.advance(CommentEvent::Comment, Who::Check);
                    NewComment::send(sent, reg, conn, self.now).ok()?;
                    let who = if theirs.author.display_name.is_empty() {
                        "someone"
                    } else {
                        &theirs.author.display_name
                    };
                    said = Some(format!("{key}: a new comment of {who}"));
                }
            }
            _ => {}
        }
        NewComment::put(
            conn,
            PRINT,
            key,
            &json!({"updated": updated, "since": moved_to}),
        );
        said
    }

    pub fn follow(&self, reg: &Registry, conn: &mut Connection) -> Vec<String> {
        let own = OwnComments::of(conn, self.data["meId"].as_str().unwrap_or(""));
        let mut yours = Vec::new();
        let mut due = Vec::new();
        for row in self.data["rows"].as_array().into_iter().flatten() {
            let (Some(key), Some(updated)) = (row["key"].as_str(), row["updated"].as_str()) else {
                continue;
            };
            if row["mine"] == true {
                yours.push(key);
                if !updated.is_empty() {
                    due.extend(self.due(conn, key, updated).map(|ticket| (ticket, updated)));
                }
            }
        }
        let mut lines = Vec::new();
        if !due.is_empty() {
            let keys: Vec<TicketKey> = due.iter().map(|(key, _)| key.clone()).collect();
            for ((key, updated), read) in due.iter().zip(self.board.comments_of(&keys)) {
                if let Ok(Some(found)) = read.result {
                    lines.extend(self.one(reg, conn, key.as_str(), updated, &found, &own));
                }
            }
        }
        lines.extend(self.left(reg, conn, &yours));
        lines
    }

    fn left(&self, reg: &Registry, conn: &mut Connection, yours: &[&str]) -> Vec<String> {
        let waiting = KeyState::list(conn, reg, Some(NewComment::TABLE)).unwrap_or_default();
        let mut lines = Vec::new();
        for one in waiting
            .iter()
            .filter(|one| one.state == "new" && !yours.iter().any(|key| *key == one.key))
        {
            let machine = NewComment::of(conn, &one.key);
            let sent = machine.advance(CommentEvent::Answer, Who::Check);
            if NewComment::send(sent, reg, conn, self.now).is_ok() {
                lines.push(format!(
                    "{}: no longer yours, its new comment is cleared",
                    one.key
                ));
            }
        }
        lines
    }
}
