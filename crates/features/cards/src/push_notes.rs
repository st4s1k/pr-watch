//! What the push and rebase crates kept for a card: its Auto-push switch, the last push, why a staged one waits, and
//! what the last rebase did.
use prw_core::keep;
use prw_core::store::Connection;
use prw_core::wire::Failure;
use prw_pr::engine::CARRIED;
use prw_pr::pr::Pr;
use serde_json::{json, Value};

pub struct PushNotes {
    /// The card's own Auto-push switch (off until its owner flips it).
    pub auto: bool,
    /// The last push prw made to the PR: `{sha, ids}` (the push crate's note `pushed`).
    pub pushed: Value,
    /// Why the staged push waits for your own checkout (the push crate's note `pushhold`); empty when it does not.
    pub hold: String,
    /// The head a push lost its lease at (the push crate's note `pushlost`); empty when none did.
    pub lost: String,
    /// What the last rebase did to the PR (the rebase crate's note `rebase-result`); null before one did.
    pub rebase: Value,
    /// The private review moved to a head whose patches were the same (the engine's note `review-carried`); null before.
    carried: Value,
}

impl PushNotes {
    /// The notes of the PR `key`.
    pub(crate) fn of(conn: &Connection, key: &str) -> Result<Self, Failure> {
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
            carried: keep::Keep::on(conn)
                .note_get(CARRIED, key)?
                .and_then(|text| serde_json::from_str(&text).ok())
                .unwrap_or_default(),
        })
    }

    /// The card's Auto-push switch, and its Push step's line: the push made at `head` (its sha and the items it fixed),
    /// else why nothing is pushed, when the fixes wait for your push (the card is in `state`).
    pub fn line(&self, state: Pr, head: &str) -> Value {
        let mut push = json!({"on": self.auto});
        let hold = if state == Pr::Staged {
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

    /// The private review moved to `head` because no patch changed: the head it was on, the base and its head. Null for
    /// any other head.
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

    /// What the last rebase did to the PR, while it is about `head`: a push that made this head, or a skip of it.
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
