//! Your answer to a question that did not reach its session. It is kept with the question it answers, so the card's
//! box holds it till it arrives: answering the question drops it, and so does a new question (its text differs).
use crate::Error;
use prw_core::keep;
use prw_core::store::Connection;
use serde_json::{json, Value};

const NOTE: &str = "ticket-unsent";

/// Keep `text` as the unsent answer to `question` of `key`.
pub fn keep_text(
    conn: &mut Connection,
    key: &str,
    (question, text): (&str, &str),
) -> Result<(), Error> {
    let kept = json!({"question": question, "text": text}).to_string();
    keep::note_put(conn, NOTE, key, &kept).map_err(Error::from)
}

/// The words of `key`'s unsent answer, when they answer `question`.
pub fn of(conn: &Connection, key: &str, question: &str) -> Option<String> {
    let kept: Value =
        serde_json::from_str(&keep::note_get(conn, NOTE, key).ok().flatten()?).ok()?;
    (kept["question"] == question)
        .then(|| kept["text"].as_str().map(String::from))
        .flatten()
}

/// The question is answered: nothing is unsent.
pub fn clear(conn: &mut Connection, key: &str) -> Result<(), Error> {
    keep::note_del(conn, NOTE, key).map_err(Error::from)
}
