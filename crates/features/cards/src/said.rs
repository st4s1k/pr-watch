//! What your session said of each teammate's comment (`prw settled`, `prw your-call`): its word and why, the reply it drafted, when that
//! went up (or got no answer), and the push that carried the fix. The page draws "fixed, pushed abc1234 · replied".
use prw_core::keep;
use prw_core::store::Connection;
use prw_core::wire::Failure;
use prw_pr::engine::{REPLY_POSTED_AT, REPLY_UNSURE};
use prw_pr::picture::Thread;
use serde_json::{json, Map, Value};

/// {<thread id>: {state, why, reply, posted, pushed, unsure}} for the threads your session has said a word on.
pub fn of(
    conn: &Connection,
    key: &str,
    threads: &[Thread],
    pushed: &Value,
) -> Result<Value, Failure> {
    let mut found = Map::new();
    for thread in threads {
        let at = format!("{key}/{}", thread.id);
        let Some(said) = keep::note_get(conn, "said", &at)? else {
            continue;
        };
        let (state, why) = said.split_once(": ").unwrap_or((&said, ""));
        let reply = keep::Replies::on(conn).last(key, &thread.id)?;
        let posted = keep::note_get(conn, REPLY_POSTED_AT, &at)?
            .filter(|_| reply.as_ref().is_some_and(|(_, up)| *up));
        let carried = pushed["ids"]
            .as_array()
            .is_some_and(|ids| ids.iter().any(|id| id.as_str() == Some(thread.id.as_str())));
        found.insert(
            thread.id.clone(),
            json!({
                "state": state, "why": why, "reply": reply.map(|(body, _)| body).unwrap_or_default(), "posted": posted,
                "pushed": pushed["sha"].as_str().filter(|_| carried),
                "unsure": keep::note_get(conn, REPLY_UNSURE, &at)?.is_some(),
            }),
        );
    }
    Ok(Value::Object(found))
}
