//! A ticket's card on the tab: what PR Watch's session on it holds, none for a ticket it is not on. Its open question
//! (with the drafts it names), the dialog open in its window, the repo, the Fully automatic switch, and Stop while a
//! session runs.
use std::path::Path;

use prw_core::store::Connection;
use serde_json::{json, Value};

use crate::{autofix, dialog, drafts, flow, round, unsent, words, work};

/// The link from a row to its card on My PRs while PR Watch's session runs on the ticket: the card of its story.
pub fn on_prs(conn: &Connection, key: &str, story: Option<&str>) -> Option<String> {
    (!flow::live_sessions_of(conn, key).is_empty())
        .then(|| format!("#my-prs/ticket/{}", story.unwrap_or(key)))
}

/// The card of `key`, or null: `state_dir` holds the drafts.
pub fn of(state_dir: &Path, conn: &Connection, key: &str) -> Value {
    let Some(work) = work::work_of(conn, key) else {
        return Value::Null;
    };
    let questions: Vec<Value> = words::asked(conn, key)
        .map(|text| {
            let mut one = if let Some(Value::Object(mut one)) = round::shown(conn, key) {
                one.extend([
                    ("key".into(), json!(key)),
                    ("text".into(), json!(text)),
                    ("answer".into(), Value::Null),
                ]);
                Value::Object(one)
            } else {
                let (named, found) = drafts::named(state_dir, key, &text);
                let mut one = json!({"key": key, "text": named, "answer": null});
                if !found.is_empty() {
                    one["drafts"] = json!(found);
                }
                one
            };
            if let Some(unsent) = unsent::of(conn, key, &text) {
                one["unsent"] = json!(unsent);
            }
            one
        })
        .into_iter()
        .collect();
    json!({"questions": questions, "dialog": dialog::of(conn, key), "stop": !flow::live_sessions_of(conn, key).is_empty(),
        "prs": {"full": autofix::chosen(conn, state_dir, key)}, "repo": {"name": work.repo, "why": "", "needs": ""}})
}
