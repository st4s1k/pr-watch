// The order a runner picks the items of a queue folder in (the maintainer, 2026-10-21: "I want a weighted round robin on
// the queues, to avoid item starvation"). It was devboard/hooks/reader/order.ts (the board's list, and the pick of the runner's
// queuedir.ts too). The groom's turn (cmds/groom.rs) reads this one.
// An S item of kind docs goes first, the oldest first (the maintainer,
// 2026-11-03: "small change, no tests, should be quick, those kind of items should be prioritized"). One queued over 3 days ago goes next, the oldest first (the maintainer,
// 2026-10-22: "if it stays too long our priority algo saves it from starvation"). The rest take turns over size, S S S M M L
// round and round, from the lane's saved turn; a size with no item passes its turn on (S, M, L, S); an XL takes an L's turn,
// after the L's. Inside a size: bug, parity, behaviour, feature, docs, polish, a "Move-out:" title last, then the oldest queued
// first (none first), then file order. A VIP mark is no part of it: the VIP marks lift items over this order (vip.rs, vipneeds.rs).
use super::items::{Item, Kind, Size};
use super::{record, Kept};
use jiff::Timestamp;
use serde_json::Value;
use std::path::Path;

/// The turns over size
const CYCLE: [Size; 6] = [Size::S, Size::S, Size::S, Size::M, Size::M, Size::L];
/// An item queued longer ago than this goes next, in seconds
const JUMP: i64 = 72 * 3600;

/// A queue folder's `items` at `now`, with the lane's slot of the six `turn`
pub struct Order<'a> {
    pub items: &'a [Item],
    pub turn: usize,
    pub now: Timestamp,
}

impl Order<'_> {
    /// The indexes of the items in two runs: the ones that jump (an S docs item, one over 3 days old), and the rest by the turns over
    /// size from slot `turn`
    fn laid(&self) -> [Vec<usize>; 2] {
        let items = self.items;
        let free: Vec<usize> = (0..items.len()).collect();
        let overdue = |i: usize| {
            items[i]
                .queued_at()
                .is_some_and(|at| at < self.now.as_second() - JUMP)
        };
        let small = |i: usize| items[i].size == Size::S && items[i].kind == Kind::Docs; // words only: first
        let mut jumped: Vec<usize> = free
            .iter()
            .copied()
            .filter(|i| small(*i) || overdue(*i))
            .collect();
        jumped.sort_by_key(|i| (!small(*i), items[*i].queued_at(), *i));
        let mut sizes: [Vec<usize>; 3] = Default::default();
        for i in free.iter().copied().filter(|i| !jumped.contains(i)) {
            sizes[items[i].size.slot()].push(i);
        }
        let key = |i: &usize| {
            (
                items[*i].size == Size::XL,
                items[*i].title.starts_with("Move-out:"),
                items[*i].kind.clone(),
                items[*i].queued_at(),
                *i,
            )
        };
        sizes.iter_mut().for_each(|l| l.sort_by_key(key));
        let mut turned = vec![];
        for slot in self.turn % CYCLE.len().. {
            if sizes.iter().all(Vec::is_empty) {
                break;
            }
            let mut size = CYCLE[slot % CYCLE.len()].slot();
            while sizes[size].is_empty() {
                size = (size + 1) % 3; // a size with no item passes its turn to the next: S, M, L, S
            }
            turned.push(sizes[size].remove(0));
        }
        [jumped, turned]
    }

    /// The indexes of the items in the order the runner picks them; `turn` is the lane's slot of the six
    pub fn picks(&self) -> Vec<usize> {
        self.laid().concat()
    }

    /// The lane's turn moved on past the item titled `title` (its end dots or not), which a runner started: each item the turns place before
    /// it took a slot too. None (no change) for an item that jumps, or one not in the list
    pub fn turn_past(&self, title: &str) -> Option<usize> {
        let want = title.trim_end_matches('.');
        let [_, turned] = self.laid();
        let k = turned
            .iter()
            .position(|i| self.items[*i].title.trim_end_matches('.') == want)?;
        Some((self.turn + k + 1) % CYCLE.len())
    }

    /// The lane's slot of the six, from state/queue-turns.json: under its id, else under its state name, else 0
    pub fn saved_turn(kept: &mut Kept, state: &Path, id: &str, name: &str) -> usize {
        let turns = record(kept.json(&state.join("queue-turns.json")).as_ref());
        let said = turns
            .get(id)
            .filter(|v| !v.is_null())
            .or_else(|| turns.get(name));
        let number = match said {
            Some(Value::Number(n)) => n.as_f64(),
            Some(Value::String(s)) => s.trim().parse().ok(),
            _ => None,
        };
        number.filter(|n| *n >= 0.0).map_or(0, |n| n as usize)
    }
}
