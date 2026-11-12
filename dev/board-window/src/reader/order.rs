// The order a runner picks the items of a queue folder in (the maintainer, 2026-10-21: "I want a weighted round robin on
// the queues, to avoid item starvation"). Twin of devboard/hooks/reader/order.ts (the board's list; it was the pick of the runner's
// queuedir.ts too), so the rule lives twice until the dev tools move: a change goes in both. The groom's turn (cmds/groom.rs) reads this one.
// An item Pinned goes first, in file order. An S item of kind docs goes next, the oldest first (the maintainer,
// 2026-11-03: "small change, no tests, should be quick, those kind of items should be prioritized"). One queued over 3 days ago goes next, the oldest first (the maintainer,
// 2026-10-22: "if it stays too long our priority algo saves it from starvation"). The rest take turns over size, S S S M M L
// round and round, from the lane's saved turn; a size with no item passes its turn on (S, M, L, S); an XL takes an L's turn,
// after the L's. Inside a size: bug, parity, behaviour, feature, docs, polish, a "Move-out:" title last, then the oldest queued
// first (none first), then file order. A pin named in an item's text ("Pinned: after", "Placed: last") is not read: the
// item files hold only `pinned`, and no queued item has another.
use super::items::{Item, Kind, Size};
use super::{record, Kept};
use jiff::tz::TimeZone;
use jiff::Timestamp;
use serde_json::Value;
use std::path::Path;

/// The turns over size
const CYCLE: [Size; 6] = [Size::S, Size::S, Size::S, Size::M, Size::M, Size::L];
/// An item queued longer ago than this goes next, in seconds
const JUMP: i64 = 72 * 3600;

/// When an item was queued (this Mac's time); none with none, or a date that is not one
pub(crate) fn queued(item: &Item) -> Option<i64> {
    let at: jiff::civil::DateTime = item.queued.as_deref()?.replace(' ', "T").parse().ok()?;
    Some(at.to_zoned(TimeZone::system()).ok()?.timestamp().as_second())
}

/// The size whose turn an item takes: S, M or L
fn bucket(size: Size) -> usize {
    match size {
        Size::S => 0,
        Size::M => 1,
        Size::L | Size::XL => 2,
    }
}

/// The indexes of `items` in three runs: the pinned, the ones that jump (an S docs item, one over 3 days old), and the rest by the turns over
/// size from slot `turn`
fn laid(items: &[Item], turn: usize, now: Timestamp) -> [Vec<usize>; 3] {
    let first: Vec<usize> = (0..items.len()).filter(|i| items[*i].pinned == Some(true)).collect();
    let free: Vec<usize> = (0..items.len()).filter(|i| !first.contains(i)).collect();
    let overdue = |i: usize| queued(&items[i]).is_some_and(|at| at < now.as_second() - JUMP);
    let small = |i: usize| items[i].size == Size::S && items[i].kind == Kind::Docs; // words only: right after the pinned
    let mut jumped: Vec<usize> = free.iter().copied().filter(|i| small(*i) || overdue(*i)).collect();
    jumped.sort_by_key(|i| (!small(*i), queued(&items[*i]), *i));
    let mut sizes: [Vec<usize>; 3] = Default::default();
    for i in free.iter().copied().filter(|i| !jumped.contains(i)) {
        sizes[bucket(items[i].size)].push(i);
    }
    let key = |i: &usize| (items[*i].size == Size::XL, items[*i].title.starts_with("Move-out:"), items[*i].kind.clone(), queued(&items[*i]), *i);
    sizes.iter_mut().for_each(|l| l.sort_by_key(key));
    let mut turned = vec![];
    for slot in turn % CYCLE.len().. {
        if sizes.iter().all(Vec::is_empty) {
            break;
        }
        let mut size = bucket(CYCLE[slot % CYCLE.len()]);
        while sizes[size].is_empty() {
            size = (size + 1) % 3; // a size with no item passes its turn to the next: S, M, L, S
        }
        turned.push(sizes[size].remove(0));
    }
    [first, jumped, turned]
}

/// The indexes of `items` in the order the runner picks them; `turn` is the lane's slot of the six
pub fn order(items: &[Item], turn: usize, now: Timestamp) -> Vec<usize> {
    laid(items, turn, now).concat()
}

/// The lane's turn moved on past the item titled `title` (its end dots or not), which a runner started: each item the turns place before
/// it took a slot too. None (no change) for a pinned item, one that jumps, or one not in the list
pub fn turn_past(items: &[Item], turn: usize, title: &str, now: Timestamp) -> Option<usize> {
    let want = title.trim_end_matches('.');
    let [_, _, turned] = laid(items, turn, now);
    let k = turned.iter().position(|i| items[*i].title.trim_end_matches('.') == want)?;
    Some((turn + k + 1) % CYCLE.len())
}

/// The lane's slot of the six, from state/queue-turns.json: under its id, else under its state name, else 0
pub fn turn(kept: &mut Kept, state: &Path, id: &str, name: &str) -> usize {
    let turns = record(kept.json(&state.join("queue-turns.json")).as_ref());
    let said = turns.get(id).filter(|v| !v.is_null()).or_else(|| turns.get(name));
    let number = match said {
        Some(Value::Number(n)) => n.as_f64(),
        Some(Value::String(s)) => s.trim().parse().ok(),
        _ => None,
    };
    number.filter(|n| *n >= 0.0).map_or(0, |n| n as usize)
}
