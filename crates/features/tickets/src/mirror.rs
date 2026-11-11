//! What a ticket's session says through its own words (ask, plan, ticket-needed, the PR, the build) shown in the story's
//! Ticket chat too: the chat of the story, made when there is none (a record only; its session starts by your message,
//! not by opening it). It never fails: the word that said it still succeeds.
use prw_core::chat::{Chat, TICKET};
use prw_core::store::Connection;
use prw_core::story::Story;
use prw_core::table::Who;
use serde_json::{json, Value};

/// A message of `kind` in the Ticket chat of `key`'s story, `who` saying it (the session, or the app for a line); the
/// message names `key` (fields.key).
pub fn show(
    conn: &mut Connection,
    key: &str,
    (kind, text): (&str, &str),
    who: &str,
    fields: Value,
    now: i64,
) {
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
pub fn built(conn: &mut Connection, key: &str, who: Who, now: i64) {
    let text = if who == Who::App {
        "PR Watch builds it by itself."
    } else {
        "Building it."
    };
    show(conn, key, ("status", text), "app", json!({}), now);
}
