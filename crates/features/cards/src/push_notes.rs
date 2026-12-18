use prw_pr::engine::{CARRIED, CONFLICT_UNMERGED};
use prw_pr::pr::Pr;
use prw_store::keep;
use prw_store::store::Db;
use prw_types::failure::Failure;
use serde_json::{json, Value};

pub struct PushNotes {
    pub auto: bool,
    pub pushed: Value,
    pub hold: String,
    pub lost: String,
    pub rebase: Value,
    conflict: Value,
    carried: Value,
}

impl PushNotes {
    pub(crate) fn of(conn: &Db, key: &str) -> Result<Self, Failure> {
        Ok(Self {
            auto: keep::Keep::on(conn)
                .switch(key, "auto_push")?
                .unwrap_or(false),
            pushed: keep::Keep::on(conn)
                .note_get("pushed", key)?
                .and_then(|text| serde_json::from_str(&text).ok())
                .unwrap_or_default(),
            hold: keep::Keep::on(conn)
                .note_get("pushhold", key)?
                .unwrap_or_default(),
            lost: keep::Keep::on(conn)
                .note_get("pushlost", key)?
                .unwrap_or_default(),
            rebase: keep::Keep::on(conn)
                .note_get("rebase-result", key)?
                .and_then(|text| serde_json::from_str(&text).ok())
                .unwrap_or_default(),
            conflict: keep::Keep::on(conn)
                .note_get(CONFLICT_UNMERGED, key)?
                .and_then(|text| serde_json::from_str(&text).ok())
                .unwrap_or_default(),
            carried: keep::Keep::on(conn)
                .note_get(CARRIED, key)?
                .and_then(|text| serde_json::from_str(&text).ok())
                .unwrap_or_default(),
        })
    }

    pub fn conflict_part(&self, head: &str) -> Value {
        if self.conflict["head"] == head && self.conflict["files"].is_array() {
            json!({"files": self.conflict["files"]})
        } else {
            Value::Null
        }
    }

    pub fn line(&self, state: Pr, head: &str, held: bool) -> Value {
        let mut push = json!({"on": self.auto});
        let hold = if state == Pr::Staged && held {
            Some("Fixes staged, waiting for you: Auto-push is off".to_string())
        } else if state == Pr::Pushing && !self.hold.is_empty() {
            Some(format!("Fixes staged, the push waits: {}", self.hold))
        } else {
            None
        };
        if let Some(says) = hold {
            push["holding"] = json!(true);
            push["says"] = json!(says);
            push["line"] = json!({"text": says, "needs": true});
        } else if !self.lost.is_empty() && self.lost == head {
            push["line"] = json!({"text": "not pushed: pushed meanwhile", "needs": false});
        } else if let Some(sha) = self.pushed["sha"].as_str().filter(|sha| *sha == head) {
            push["line"] = json!({
                "text": format!("pushed {}", sha.chars().take(7).collect::<String>()), "needs": false, "sha": sha,
                "ids": self.pushed["ids"], "others": [],
            });
        }
        push
    }

    pub fn carried(&self, head: &str) -> Value {
        let last = &self.carried;
        if last["to"] != head {
            return Value::Null;
        }
        let short = |name: &str| {
            last[name]
                .as_str()
                .map(|sha| sha.chars().take(7).collect::<String>())
        };
        json!({"from": short("from"), "base": last["base"], "main": short("main")})
    }

    pub fn rebase_part(&self, head: &str) -> Value {
        let last = &self.rebase;
        let about = match last["state"].as_str() {
            Some("rebased") => last["newHead"] == head,
            Some("skipped") => last["head"] == head,
            _ => false,
        };
        if !about {
            return Value::Null;
        }
        let mut shown = last.clone();
        if let Some(fields) = shown.as_object_mut() {
            fields.retain(|name, _| !["head", "main", "newHead"].contains(&name.as_str()));
        }
        shown
    }
}

#[cfg(test)]
#[path = "tests/push_notes.rs"]
mod tests;
