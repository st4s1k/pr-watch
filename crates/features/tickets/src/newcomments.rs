use crate::newcomment::{CommentEvent, NewComment, KEPT, PRINT};
use prw_core::door::KeyState;
use prw_core::jira::adf;
use prw_core::jirarest::JiraRest;
use prw_core::state::State;
use prw_core::store::Connection;
use prw_core::table::{Registry, Who};
use prw_jira::OwnComments;
use serde_json::{json, Value};

pub struct NewComments<'a> {
    pub jira: &'a dyn JiraRest,
    pub data: &'a Value,
    pub now: i64,
}

fn by(comment: &Value, account: &str) -> bool {
    comment["author"]["accountId"].as_str() == Some(account)
}

fn created(comment: &Value) -> i64 {
    prw_jira::time(comment["created"].as_str().unwrap_or("")).unwrap_or(0)
}

impl NewComments<'_> {
    fn newest<'c>(found: impl Iterator<Item = &'c Value>) -> Option<&'c Value> {
        found.max_by_key(|one| created(one))
    }

    fn kept(&self, key: &str, comment: &Value, me: &str) -> Value {
        let id = comment["id"].as_str().unwrap_or("");
        json!({"id": id, "who": comment["author"]["displayName"].as_str().unwrap_or("Someone"),
            "url": format!("{}/browse/{key}?focusedCommentId={id}", self.jira.site()),
            "at": created(comment), "asks": prw_jira::mentions(&comment["body"], me),
            "text": adf::plain(&comment["body"]).trim()})
    }

    fn one(
        &self,
        reg: &Registry,
        conn: &mut Connection,
        key: &str,
        updated: &str,
        own: &OwnComments,
    ) -> Option<String> {
        let me = self.data["meId"].as_str().unwrap_or("");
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
        let since = print["since"].as_i64().unwrap_or(self.now);
        let found = prw_jira::Issue::of(self.jira, key).comments().ok()?;
        let others = found.iter().filter(|one| !own.is_own(one));
        let theirs = Self::newest(
            others
                .clone()
                .filter(|one| !by(one, me) && created(one) > since),
        );
        let yours = Self::newest(others.filter(|one| by(one, me) && created(one) > since));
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
                NewComment::put(conn, KEPT, key, &self.kept(key, theirs, me));
                if state != Some(NewComment::New) {
                    let sent = machine.advance(CommentEvent::Comment, Who::Check);
                    NewComment::send(sent, reg, conn, self.now).ok()?;
                    said = Some(format!(
                        "{key}: a new comment of {}",
                        theirs["author"]["displayName"]
                            .as_str()
                            .unwrap_or("someone")
                    ));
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
        let mut lines = Vec::new();
        let mut yours = Vec::new();
        for row in self.data["rows"].as_array().into_iter().flatten() {
            let (Some(key), Some(updated)) = (row["key"].as_str(), row["updated"].as_str()) else {
                continue;
            };
            if row["mine"] == true {
                yours.push(key);
                if !updated.is_empty() {
                    lines.extend(self.one(reg, conn, key, updated, &own));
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
