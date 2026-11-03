//! A ticket's card on the tab: what PR Watch's session on it holds, none for a ticket it is not on. Its open question
//! (with the drafts it names), the dialog open in its window, the repo, the Fully automatic switch, and Stop while a
//! session runs.
use std::path::Path;

use prw_core::store::Connection;
use serde_json::{json, Value};

use crate::{autofix, dialog, drafts, flow, round, words, work};

/// The card of `key`, or null: `state_dir` holds the drafts.
pub fn of(state_dir: &Path, conn: &Connection, key: &str) -> Value {
    let Some(work) = work::work_of(conn, key) else {
        return Value::Null;
    };
    let questions: Vec<Value> = words::asked(conn, key)
        .map(|text| {
            if let Some(Value::Object(mut one)) = round::shown(conn, key) {
                one.extend([
                    ("key".into(), json!(key)),
                    ("text".into(), json!(text)),
                    ("answer".into(), Value::Null),
                ]);
                return Value::Object(one);
            }
            let (text, found) = drafts::named(state_dir, key, &text);
            let mut one = json!({"key": key, "text": text, "answer": null});
            if !found.is_empty() {
                one["drafts"] = json!(found);
            }
            one
        })
        .into_iter()
        .collect();
    json!({"questions": questions, "dialog": dialog::of(conn, key), "stop": !flow::live_sessions_of(conn, key).is_empty(),
        "prs": {"full": autofix::chosen(conn, state_dir, key)}, "repo": {"name": work.repo, "why": "", "needs": ""}})
}
