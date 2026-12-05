use super::moves::Move;
use super::table::Table;
use crate::reader::hang::{awake, hours_minutes, Note};
use crate::whole::Whole;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Key<'a> {
    table: &'a str,
    key: &'a str,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Signal {
    pub id: String,
    pub kind: String,
    pub key: String,
    pub table: String,
    pub state: String,
    pub since: String,
    pub line: String,
    #[serde(default)]
    pub first: String,
}

impl Signal {
    fn new(kind: &str, m: &Move, id: String, line: String) -> Signal {
        Signal {
            id,
            kind: kind.into(),
            key: m.key.clone(),
            table: m.table.clone(),
            state: m.to.clone(),
            since: m.stamp(),
            line,
            first: String::new(),
        }
    }

    fn refusals(moves: &[Move], now: Timestamp) -> Vec<Signal> {
        let open = |(i, m): (usize, &Move)| {
            let moved_on = moves[i + 1..]
                .iter()
                .any(|n| !n.refused && n.table == m.table && n.key == m.key);
            if !m.refused || m.old(now) || moved_on {
                return None;
            }
            let why = if m.why.is_empty() {
                String::new()
            } else {
                format!(": {}", m.why)
            };
            Some(Signal::new(
                "refused",
                m,
                format!("refused {} {} {}", m.table, m.key, m.stamp()),
                format!(
                    "Flow: {} {} → {} by {}{why} ({})",
                    m.key, m.from, m.to, m.by, m.table
                ),
            ))
        };
        moves.iter().enumerate().filter_map(open).collect()
    }

    fn number(limit: f64) -> String {
        if limit.fract() == 0.0 {
            format!("{}", Whole::of(limit))
        } else {
            limit.to_string()
        }
    }

    fn lates(
        moves: &[Move],
        tables: &[Table],
        now: Timestamp,
        asleep: &[Note],
        manual: bool,
    ) -> Vec<Signal> {
        let mut order: Vec<Key> = vec![];
        let mut last: HashMap<Key, &Move> = HashMap::new();
        for m in moves.iter().filter(|m| !m.refused) {
            let key = Key {
                table: m.table.as_str(),
                key: m.key.as_str(),
            };
            if last.insert(key, m).is_none() {
                order.push(key);
            }
        }
        let coming = |m: &Move| {
            m.table == "pr"
                && m.to == "in_review"
                && last
                    .get(&Key {
                        table: "pass",
                        key: m.key.as_str(),
                    })
                    .is_some_and(|pass| matches!(pass.to.as_str(), "queued" | "running" | "paused"))
        };
        let late = |m: &Move| {
            if coming(m) || (manual && m.table == "pr") {
                return None;
            }
            let t = tables.iter().find(|t| t.name == m.table)?;
            let (limit, minutes) = (*t.limits.get(&m.to)?, awake(m.at, now, asleep));
            if minutes <= limit || m.old(now) {
                return None;
            }
            let owner = t
                .owners
                .get(&m.to)
                .filter(|owner| !owner.is_empty())
                .map(|owner| format!(", owner {owner}"))
                .unwrap_or_default();
            let word = t.labels.get(&m.to).unwrap_or(&m.to);
            let line = format!(
                "Flow: {} {word} {} (limit {}){owner}",
                m.key,
                hours_minutes(minutes),
                Signal::number(limit)
            );
            Some(Signal::new(
                "late",
                m,
                format!("late {} {} {} {}", m.table, m.key, m.to, m.stamp()),
                line,
            ))
        };
        order.iter().filter_map(|key| late(last[key])).collect()
    }

    pub fn all_of(
        moves: &[Move],
        tables: &[Table],
        now: Timestamp,
        asleep: &[Note],
        manual: bool,
    ) -> Vec<Signal> {
        Signal::refusals(moves, now)
            .into_iter()
            .chain(Signal::lates(moves, tables, now, asleep, manual))
            .collect()
    }

    pub fn merged(old: &[Signal], open: Vec<Signal>, at: &str) -> Vec<Signal> {
        let kept = |s: Signal| {
            let was = old.iter().find(|o| o.id == s.id);
            Signal {
                first: was.map_or(at.to_string(), |o| o.first.clone()),
                ..s
            }
        };
        open.into_iter().map(kept).collect()
    }
}
