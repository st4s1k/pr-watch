//! The rounds of a review map's Reviewing now row: one per pass that began (a first start or an again), with when it began,
//! what kind it was and how it ended. A pause and a resume are the same round.
use prw_core::door::MoveRow;
use serde_json::{json, Value};

/// How a round ended, by the move that ended it.
fn outcome(event: &str) -> &'static str {
    match event {
        "done" => "reviewed",
        "stop" => "stopped",
        "hung" => "hung",
        _ => "dropped",
    }
}

/// `{"at", "kind", "outcome"}` per round of the key's moves, oldest first; a round still going is "running".
pub fn of(moves: &[MoveRow]) -> Vec<Value> {
    let mut rounds: Vec<Value> = Vec::new();
    for row in moves {
        match (row.from.as_str(), row.to.as_str()) {
            ("queued" | "ended", "running") => rounds.push(json!({
                "at": row.at,
                "kind": if row.from == "ended" { "recheck" } else { "review" },
                "outcome": "running",
            })),
            ("running" | "paused", "ended") => {
                if let Some(last) = rounds.last_mut() {
                    last["outcome"] = json!(outcome(&row.event));
                }
            }
            _ => {}
        }
    }
    rounds
}
