// The flow watch's signals, from PR Watch's moves and tables, read through prw (`prw state moves --since <day> --json`, `prw
// tables --json`): the maintainer, 2026-10-21: "a monitoring of some sort, to catch bugs in flow in time". Two signals, from
// table data only, no rule per case: (1) a move that was refused (the tables have no row for it), (2) a key in one state past
// that state's time limit. A signal is open until its key moves on. The Mac's sleep never counts as time in a state. Pure:
// flowlook.rs reads the world and tells the dev chat. Twin of runner/ts/flow.ts, which is gone; tests/flowlook.rs.
use super::moves::Move;
use super::table::Table;
use crate::reader::hang::{awake, hours_minutes, Note};
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// A key in its table: (table, key)
type Key<'a> = (&'a str, &'a str);

/// An open signal as state/flow.json keeps it. `kind`: refused or late; `first`: when it was first seen; `said`: the dev chat
/// was told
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
    #[serde(default)]
    pub said: bool,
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
            said: false,
        }
    }

    /// Signal 1: a refused move, its key not moved on since (a refused move did not happen)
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

    /// A limit as its table wrote it: 5, 2.5
    fn number(limit: f64) -> String {
        if limit.fract() == 0.0 {
            format!("{}", limit as i64)
        } else {
            limit.to_string()
        }
    }

    /// Signal 2: a key's last state is past its limit (minutes awake). A PR In review whose review pass is coming (its last pass
    /// move leads to queued, running or paused) is not late: it waits on the pass, which has its own limits. While checks are
    /// Manual no PR state is late: nothing moves a PR until Check now is pressed (the maintainer, 2026-11-08), and when Manual ends
    /// the whole time in the state counts
    fn lates(
        moves: &[Move],
        tables: &[Table],
        now: Timestamp,
        asleep: &[Note],
        manual: bool,
    ) -> Vec<Signal> {
        let mut order: Vec<Key> = vec![]; // each key by its first move
        let mut last: HashMap<Key, &Move> = HashMap::new();
        for m in moves.iter().filter(|m| !m.refused) {
            let key: Key = (m.table.as_str(), m.key.as_str());
            if last.insert(key, m).is_none() {
                order.push(key);
            }
        }
        let coming = |m: &Move| {
            m.table == "pr"
                && m.to == "in_review"
                && last
                    .get(&("pass", m.key.as_str()))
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

    /// The open signals, the moves oldest first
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

    /// The saved list with the signals open now: each keeps its first time and whether it was said; a closed one is gone
    pub fn merged(old: &[Signal], open: Vec<Signal>, at: &str) -> Vec<Signal> {
        let kept = |s: Signal| {
            let was = old.iter().find(|o| o.id == s.id);
            Signal {
                first: was.map_or(at.to_string(), |o| o.first.clone()),
                said: was.is_some_and(|o| o.said),
                ..s
            }
        };
        open.into_iter().map(kept).collect()
    }
}
