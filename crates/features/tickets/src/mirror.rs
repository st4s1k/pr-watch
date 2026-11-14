//! What a ticket's session says through its own words (ask, plan, ticket-needed, the PR, the build) shown in the story's
//! Ticket chat too: the chat of the story, made when there is none (a record only; its session starts by your message,
//! not by opening it). It never fails: the word that said it still succeeds.
use prw_core::chat::{Chat, TICKET};
use prw_core::store::Connection;
use prw_core::story::Story;
use prw_core::table::Who;
use serde_json::{json, Value};

/// The Ticket chat of `key`'s story, at `now`.
pub struct Mirror<'a> {
    pub key: &'a str,
    pub now: i64,
}

impl Mirror<'_> {
    /// A message of `kind` in the Ticket chat of the story, `who` saying it (the session, or the app for a line); the
    /// message names the ticket (fields.key).
    pub fn show(&self, conn: &mut Connection, kind: &str, text: &str, who: &str, fields: Value) {
        let Self { key, now } = *self;
        let story = Story::of(conn, key).key;
        let Ok(chat) = Chat::open_record(conn, TICKET, &json!({"key": story}), now) else {
            return;
        };
        let mut fields = fields;
        fields["key"] = json!(key);
        if kind == "plan" && fields["build"].is_null() {
            fields["build"] = json!(key);
        }
        let _ = Chat::add(conn, &chat.id, who, kind, text, &fields, now);
    }

    /// The build started: the plan card loses its Build it. Started by itself, the card says so.
    pub fn built(&self, conn: &mut Connection, who: Who) {
        let text = if who == Who::App {
            "PR Watch builds it by itself."
        } else {
            "Building it."
        };
        self.show(conn, "status", text, "app", json!({}));
    }
}
