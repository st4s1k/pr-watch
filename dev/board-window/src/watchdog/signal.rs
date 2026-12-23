use super::moves::Move;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};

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

    pub fn all_of(moves: &[Move], now: Timestamp) -> Vec<Signal> {
        Signal::refusals(moves, now)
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
