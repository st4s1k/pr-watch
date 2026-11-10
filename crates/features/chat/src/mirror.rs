//! What a ticket's session says through its own words (ask, plan, ticket-needed, the PR, the build) shown in the ticket's
//! Ticket chat too: the chat of the story, made when there is none (a record only; its session starts by your message,
//! not by opening it). It never fails: a ticket's word that mirrors still succeeds.
use prw_core::store::Connection;
use serde_json::{json, Value};

use crate::spec::TICKET;
use crate::store;

/// A message of `kind` in the Ticket chat of `story`, `who` saying it; the message names `key` (fields.key).
pub fn show(
    conn: &mut Connection,
    story: &str,
    (key, kind, text): (&str, &str, &str),
    who: &str,
    fields: Value,
    now: i64,
) {
    let Ok(chat) = store::open_record(conn, TICKET, &json!({"key": story}), now) else {
        return;
    };
    let mut fields = fields;
    fields["key"] = json!(key);
    if kind == "plan" && fields["build"].is_null() {
        fields["build"] = json!(key);
    }
    let _ = store::add(conn, &chat.id, (who, kind, text), &fields, now);
}
