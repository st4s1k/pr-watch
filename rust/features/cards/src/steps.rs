//! A ticket's steps under its card, Read to PR: the strip the card shows while the ticket works. They come from the
//! ticket's kept step; a ticket with none kept has no steps.
use prw_core::door;
use prw_core::store::Connection;
use prw_core::table::{Owner, Registry};
use prw_core::wire::Failure;
use serde_json::{json, Value};

const STEP: &str = "step";
/// The strip's stages and the step states that stand at each.
const STAGES: [(&str, &[&str]); 5] = [
    ("Read", &["read"]),
    ("Plan", &["plan", "plan_ready"]),
    ("Build", &["build"]),
    ("Test", &["test"]),
    ("PR", &["pr"]),
];

/// A stage is `done` behind the step, `you` or `run` at it (by its owner), and `wait` ahead of it.
pub fn of(conn: &Connection, reg: &Registry, ticket: &str) -> Result<Vec<Value>, Failure> {
    let (Some(table), false) = (reg.table(STEP), ticket.is_empty()) else {
        return Ok(Vec::new());
    };
    let Some(kept) = door::read(conn, STEP, ticket)? else {
        return Ok(Vec::new());
    };
    let at = STAGES
        .iter()
        .position(|(_, states)| states.contains(&kept.state.as_str()));
    let def = table.state(&kept.state);
    let owner = def.map_or(Owner::Nobody, |state| state.owner);
    let words = def.map_or("", |state| state.word);
    Ok(STAGES
        .iter()
        .enumerate()
        .map(|(n, (name, _))| {
            let (state, said) = match at {
                None => ("done", ""),
                Some(at) if n < at => ("done", ""),
                Some(at) if n == at => (if owner == Owner::You { "you" } else { "run" }, words),
                Some(_) => ("wait", ""),
            };
            json!({"name": name, "state": state, "words": said})
        })
        .collect())
}
