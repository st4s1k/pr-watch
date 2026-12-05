use super::items::{Item, Kind, Size};
use super::{record, Kept};
use crate::whole::Whole;
use jiff::Timestamp;
use serde_json::Value;
use std::path::Path;

const CYCLE: [Size; 6] = [Size::S, Size::S, Size::S, Size::M, Size::M, Size::L];
const JUMP: i64 = 72 * 3600;

pub struct Order<'a> {
    pub items: &'a [Item],
    pub turn: usize,
    pub now: Timestamp,
}

impl Order<'_> {
    fn laid(&self) -> [Vec<usize>; 2] {
        let items = self.items;
        let free: Vec<usize> = (0..items.len()).collect();
        let overdue = |i: usize| {
            items[i]
                .queued_at()
                .is_some_and(|at| at < self.now.as_second() - JUMP)
        };
        let small = |i: usize| items[i].size == Size::S && items[i].kind == Kind::Docs;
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
        for l in &mut sizes {
            l.sort_by_key(key);
        }
        let mut turned = vec![];
        for slot in self.turn % CYCLE.len().. {
            if sizes.iter().all(Vec::is_empty) {
                break;
            }
            let mut size = CYCLE[slot % CYCLE.len()].slot();
            while sizes[size].is_empty() {
                size = (size + 1) % 3;
            }
            turned.push(sizes[size].remove(0));
        }
        [jumped, turned]
    }

    pub fn picks(&self) -> Vec<usize> {
        self.laid().concat()
    }

    pub fn turn_past(&self, title: &str) -> Option<usize> {
        let want = title.trim_end_matches('.');
        let [_, turned] = self.laid();
        let k = turned
            .iter()
            .position(|i| self.items[*i].title.trim_end_matches('.') == want)?;
        Some((self.turn + k + 1) % CYCLE.len())
    }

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
        number.map_or(0, Whole::count)
    }
}
