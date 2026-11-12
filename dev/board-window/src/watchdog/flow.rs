// The flow watch's signals, from PR Watch's moves and tables, read through prw (`prw state moves --since <day> --json`, `prw
// tables --json`): the maintainer, 2026-10-21: "a monitoring of some sort, to catch bugs in flow in time". Two signals, from
// table data only, no rule per case: (1) a move that was refused (the tables have no row for it), (2) a key in one state past
// that state's time limit. A signal is open until its key moves on. The Mac's sleep never counts as time in a state. Pure:
// flowlook.rs reads the world and tells the dev chat. Twin of runner/ts/flow.ts, which is gone; tests/flowlook.rs.
use crate::reader::hang::{awake, hours_minutes, Note};
use crate::reader::holds::iso;
use jiff::tz::TimeZone;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};

pub const EVERY: i64 = 600; // seconds between two looks
pub const FILE: &str = "flow.json"; // in state/: the look's time, why its last read failed, the open signals
const DAY: f64 = 24.0 * 60.0; // minutes: refusals are looked at for a day

/// A table of `prw tables --json`, per state: its words, its owner and the minutes it may stay (left out: no limit)
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Table {
    pub name: String,
    pub labels: BTreeMap<String, String>,
    pub owners: BTreeMap<String, String>,
    pub limits: BTreeMap<String, f64>,
}

/// One move of `prw state moves --json`
#[derive(Clone, Debug, PartialEq)]
pub struct Move {
    pub at: Timestamp,
    pub table: String,
    pub key: String,
    pub from: String,
    pub to: String,
    pub by: String,
    pub refused: bool,
    pub why: String,
}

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

fn text(v: &Value) -> String {
    v.as_str().unwrap_or("").to_string()
}

/// The tables in what `prw tables --json` printed; none when it has no list of tables. A field of the wrong kind is left out:
/// prw's output never stops the watchdog
pub fn tables_of(json: &Value) -> Option<Vec<Table>> {
    let table = |t: &Value| {
        let mut table = Table { name: text(&t["name"]), ..Table::default() };
        for s in t["states"].as_array().into_iter().flatten() {
            let Some(id) = s["id"].as_str() else { continue };
            s["word"].as_str().map(|word| table.labels.insert(id.to_string(), word.to_string()));
            s["owner"].as_str().map(|owner| table.owners.insert(id.to_string(), owner.to_string()));
            s["limit"].as_f64().map(|limit| table.limits.insert(id.to_string(), limit));
        }
        table
    };
    Some(json["tables"].as_array()?.iter().filter(|t| t.is_object()).map(table).collect())
}

/// The moves in what `prw state moves --json` printed, oldest first as prw gives them; none when it has no list of moves
pub fn moves_of(json: &Value) -> Option<Vec<Move>> {
    let one = |m: &Value| {
        let at = iso(m["at"].as_str()?)?;
        Some(Move { at, table: text(&m["tbl"]), key: text(&m["key"]), from: text(&m["from"]), to: text(&m["to"]), by: text(&m["by"]), refused: m["refused"] == true, why: text(&m["why"]) })
    };
    Some(json["moves"].as_array()?.iter().filter_map(one).collect())
}

/// Past the day signals look back
fn old(m: &Move, now: Timestamp) -> bool {
    (now.as_millisecond() - m.at.as_millisecond()) as f64 / 60000.0 > DAY
}

/// A time as the runner writes one: this Mac's, to the second
fn iso_seconds(at: Timestamp) -> String {
    at.to_zoned(TimeZone::system()).strftime("%Y-%m-%dT%H:%M:%S").to_string()
}

/// A key in its table: (table, key)
type Key<'a> = (&'a str, &'a str);

fn signal(kind: &str, m: &Move, id: String, line: String) -> Signal {
    Signal { id, kind: kind.into(), key: m.key.clone(), table: m.table.clone(), state: m.to.clone(), since: iso_seconds(m.at), line, first: String::new(), said: false }
}

/// Signal 1: a refused move, its key not moved on since (a refused move did not happen)
fn refusals(moves: &[Move], now: Timestamp) -> Vec<Signal> {
    let open = |(i, m): (usize, &Move)| {
        let moved_on = moves[i + 1..].iter().any(|n| !n.refused && n.table == m.table && n.key == m.key);
        if !m.refused || old(m, now) || moved_on {
            return None;
        }
        let why = if m.why.is_empty() { String::new() } else { format!(": {}", m.why) };
        Some(signal("refused", m, format!("refused {} {} {}", m.table, m.key, iso_seconds(m.at)), format!("Flow: {} {} → {} by {}{why} ({})", m.key, m.from, m.to, m.by, m.table)))
    };
    moves.iter().enumerate().filter_map(open).collect()
}

/// A limit as its table wrote it: 5, 2.5
fn number(limit: f64) -> String {
    if limit.fract() == 0.0 { format!("{}", limit as i64) } else { limit.to_string() }
}

/// Signal 2: a key's last state is past its limit (minutes awake). A PR In review whose review pass is coming (its last pass
/// move leads to queued, running or paused) is not late: it waits on the pass, which has its own limits. While checks are
/// Manual no PR state is late: nothing moves a PR until Check now is pressed (the maintainer, 2026-11-08), and when Manual ends
/// the whole time in the state counts
fn lates(moves: &[Move], tables: &[Table], now: Timestamp, asleep: &[Note], manual: bool) -> Vec<Signal> {
    let mut order: Vec<Key> = vec![]; // each key by its first move
    let mut last: HashMap<Key, &Move> = HashMap::new();
    for m in moves.iter().filter(|m| !m.refused) {
        let key: Key = (m.table.as_str(), m.key.as_str());
        if last.insert(key, m).is_none() {
            order.push(key);
        }
    }
    let coming = |m: &Move| m.table == "pr" && m.to == "in_review" && last.get(&("pass", m.key.as_str())).is_some_and(|pass| matches!(pass.to.as_str(), "queued" | "running" | "paused"));
    let late = |m: &Move| {
        if coming(m) || (manual && m.table == "pr") {
            return None;
        }
        let t = tables.iter().find(|t| t.name == m.table)?;
        let (limit, minutes) = (*t.limits.get(&m.to)?, awake(m.at, now, asleep));
        if minutes <= limit || old(m, now) {
            return None;
        }
        let owner = t.owners.get(&m.to).filter(|owner| !owner.is_empty()).map(|owner| format!(", owner {owner}")).unwrap_or_default();
        let word = t.labels.get(&m.to).unwrap_or(&m.to);
        let line = format!("Flow: {} {word} {} (limit {}){owner}", m.key, hours_minutes(minutes), number(limit));
        Some(signal("late", m, format!("late {} {} {} {}", m.table, m.key, m.to, iso_seconds(m.at)), line))
    };
    order.iter().filter_map(|key| late(last[key])).collect()
}

/// The open signals, the moves oldest first
pub fn signals_of(moves: &[Move], tables: &[Table], now: Timestamp, asleep: &[Note], manual: bool) -> Vec<Signal> {
    refusals(moves, now).into_iter().chain(lates(moves, tables, now, asleep, manual)).collect()
}

/// The saved list with the signals open now: each keeps its first time and whether it was said; a closed one is gone
pub fn merged(old: &[Signal], open: Vec<Signal>, at: &str) -> Vec<Signal> {
    let kept = |s: Signal| {
        let was = old.iter().find(|o| o.id == s.id);
        Signal { first: was.map_or(at.to_string(), |o| o.first.clone()), said: was.is_some_and(|o| o.said), ..s }
    };
    open.into_iter().map(kept).collect()
}
