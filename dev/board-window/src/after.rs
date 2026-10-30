// A queue row that waits for another item (the maintainer, 2026-10-30: it says "after <item>" where its place number
// would be, and sorts after that item). The runner skips such a row until its needs are done (queuedir.ts), so the
// list is shown in the order the rows can build.
use crate::read::{count, list, text};
use serde_json::Value;

/// The ids an item still waits for, in the order of its `Needs:` lines (`after` in the read)
fn needs(x: &Value) -> Vec<&str> {
    list(&x["after"]).iter().filter_map(Value::as_str).collect()
}

/// The queue in the order its items can build: an item that waits for another one of this queue comes right after it;
/// the rest (no need, or a need in another lane) stay as they stood
pub fn by_needs(mut left: Vec<&Value>) -> Vec<&Value> {
    let mut out: Vec<&Value> = vec![];
    while !left.is_empty() {
        let ready = |x: &&Value| !needs(x).iter().any(|n| left.iter().any(|o| text(o, "id") == *n));
        let at = left.iter().position(ready).unwrap_or(0); // a loop of needs: as it stood
        out.push(left.remove(at));
    }
    out
}

/// A row's place cell: nothing while it builds; "after <item>" while it waits, the item furthest down `next` that it
/// waits for (the last of its needs when none is in `next`); else its place number (the read's own `n`, so "Pause here"
/// stops before the number it says)
pub fn place(x: &Value, next: &[&Value]) -> String {
    if x["building"].as_bool() == Some(true) {
        return String::new();
    }
    let furthest = needs(x)
        .into_iter()
        .max_by_key(|n| next.iter().position(|o| text(o, "id") == *n));
    match furthest {
        Some(need) => format!("after {need}"),
        None => count(x, "n").to_string(),
    }
}
