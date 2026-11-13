// A queue row that waits for another item (the maintainer, 2026-10-30: it sorts after that item; 2026-11-02: it says
// "after <item>" as a grey note after its title, and keeps its place number). The runner skips such a row until its needs are done (`buildable` in loops/lane.rs), so the
// list is shown in the order the rows can build.
use crate::reader::queue::QueueRow;

/// The queue in the order its items can build: an item that waits for another one of this queue comes right after it;
/// the rest (no need, or a need in another lane) stay as they stood
pub fn by_needs(mut left: Vec<&QueueRow>) -> Vec<&QueueRow> {
    let mut out: Vec<&QueueRow> = vec![];
    while !left.is_empty() {
        let ready = |x: &&QueueRow| !x.after.iter().any(|n| left.iter().any(|o| o.id == *n));
        let at = left.iter().position(ready).unwrap_or(0); // a loop of needs: as it stood
        out.push(left.remove(at));
    }
    out
}

/// What a row says after its title while it waits: "after <item>", the item furthest down `next` that it waits for
/// (the last of its needs when none is in `next`); nothing when it waits for none
pub fn after_note(x: &QueueRow, next: &[&QueueRow]) -> String {
    let furthest = x.after.iter().max_by_key(|n| next.iter().position(|o| o.id == **n));
    furthest.map_or(String::new(), |need| format!("after {need}{}", if x.after_parked.contains(need) { " (parked)" } else { "" }))
}

/// The item the note's "after" names: the same one `after_note` says
pub fn after_need(x: &QueueRow, next: &[&QueueRow]) -> String {
    x.after.iter().max_by_key(|n| next.iter().position(|o| o.id == **n)).cloned().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(id: &str, after: &[&str]) -> QueueRow {
        QueueRow { id: id.into(), after: after.iter().map(|a| a.to_string()).collect(), ..QueueRow::default() }
    }

    #[test]
    fn a_row_that_waits_sits_right_after_the_item_it_needs() {
        let (a, b, c) = (row("a", &["c"]), row("b", &[]), row("c", &[]));
        let order: Vec<&str> = by_needs(vec![&a, &b, &c]).iter().map(|r| r.id.as_str()).collect();
        assert_eq!(order, ["b", "c", "a"]);
        let next = by_needs(vec![&a, &b, &c]);
        assert_eq!(after_note(&a, &next), "after c");
        assert_eq!(after_note(&b, &next), "", "no need, no note");
        let looped = (row("x", &["y"]), row("y", &["x"]));
        assert_eq!(by_needs(vec![&looped.0, &looped.1]).len(), 2, "a loop of needs: as it stood");
    }
}
