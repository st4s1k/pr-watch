//! What a story's session says across the story and its subtasks. One session works them one after another and asks
//! under the key of the ticket it is on, so the story's row and card show the questions open among all of them, each
//! under its key, and the line of where the subtasks' PRs stand (prstand.rs).
use std::collections::HashMap;

use prw_core::store::Connection;
use serde_json::{json, Value};

use crate::ticket::Ticket;
use crate::words;

/// {story: its subtasks' keys}, for each story that has any, in the read's order.
pub fn families(rows: &[&Value]) -> HashMap<String, Vec<String>> {
    let mut found: HashMap<String, Vec<String>> = HashMap::new();
    for row in rows {
        if let (Some(parent), Some(key)) = (row["parent"]["key"].as_str(), row["key"].as_str()) {
            found.entry(parent.into()).or_default().push(key.into());
        }
    }
    found
}

/// The keys whose questions a card lists: the ticket's own, then its subtasks'.
pub fn keys(key: &str, family: &[String]) -> Vec<String> {
    std::iter::once(key.to_string())
        .chain(family.iter().cloned())
        .collect()
}

/// (key, question) of each question open among `keys`, in their order.
pub fn asking(conn: &Connection, keys: &[String]) -> Vec<(String, String)> {
    keys.iter()
        .filter_map(|key| words::asked(conn, key).map(|text| (key.clone(), text)))
        .collect()
}

/// The steps a story's PR line may stand in for: its session is not before the PR (or has none).
fn shows_prs(state: &str) -> bool {
    matches!(state, "" | "pr" | "finishing")
}

/// The story's stage line: its own kept step `base` with the open questions of its family added (`asks` the first,
/// `told` all, each with its key), and `stand` (where the subtasks' PRs are, prstand.rs) in the words' place while
/// the story's own step is none or at its PR. A story whose family says nothing keeps `base` as it is.
pub fn stage(
    conn: &Connection,
    (key, family): (&str, &[String]),
    base: Option<Value>,
    stand: Option<String>,
) -> Option<Value> {
    if family.is_empty() {
        return base;
    }
    let asked = asking(conn, &keys(key, family));
    let state = base.as_ref().and_then(|one| one["state"].as_str());
    let stand = stand.filter(|_| shows_prs(state.unwrap_or("")));
    if asked.is_empty() && stand.is_none() {
        return base;
    }
    let mut line =
        base.unwrap_or_else(|| json!({"state": "", "word": "", "text": "", "reminded": null}));
    if let Some((_, first)) = asked.first().filter(|_| line["asks"].is_null()) {
        line["asks"] = json!(first);
    }
    if !asked.is_empty() {
        line["told"] = json!(asked
            .iter()
            .map(|(key, question)| json!({"key": key, "question": question}))
            .collect::<Vec<_>>());
    }
    if let Some(text) = stand {
        line["text"] = json!(text);
    }
    Some(line)
}

/// True when `key` or one of its subtasks has a step kept: its row has the Steps link.
pub fn has_steps(conn: &Connection, key: &str, family: &[String]) -> bool {
    keys(key, family)
        .iter()
        .any(|one| Ticket::of(conn, one).step_word().is_some())
}
