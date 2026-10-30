//! What a ticket's session says through its own words (ask, plan, ticket-needed, the PR, the build) shown in the story's
//! Ticket chat too (prw-chat's mirror). It never fails: the word that said it still succeeds.
use prw_core::store::Connection;
use serde_json::{json, Value};

use crate::others::story_of;

/// A message of `kind` in the Ticket chat of `key`'s story, `who` saying it (the session, or the app for a line).
pub fn show(
    conn: &mut Connection,
    key: &str,
    (kind, text): (&str, &str),
    who: &str,
    fields: Value,
    now: i64,
) {
    let story = story_of(conn, key);
    prw_chat::mirror::show(conn, &story, (key, kind, text), who, fields, now);
}

/// The build started: the plan card loses its Build it. Started by itself, the card says so.
pub fn built(conn: &mut Connection, key: &str, by: &str, now: i64) {
    let text = if by == "app" {
        "PR Watch builds it by itself."
    } else {
        "Building it."
    };
    show(conn, key, ("status", text), "app", json!({}), now);
}
