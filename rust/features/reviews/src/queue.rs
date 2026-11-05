//! The queue of passes that wait for a worker: one entry per PR, and the order they start in. The ones asked for (Review
//! now, Go first) go first in the order they were asked, then the ones you placed, then the ones that waited `max_wait`
//! or longer (oldest first), then the smallest. The retries come after those, and the short passes last of all.
use prw_core::keep;
use prw_core::store::Connection;
use prw_core::wire::Failure;
use serde::{Deserialize, Serialize};

const KIND: &str = "queue";
const ASKS: &str = "asks";

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Entry {
    /// When it was queued, and how many lines the PR has.
    pub at: i64,
    pub lines: u32,
    /// The number of the press that asked for it (Review now, Go first); the next press has the next number.
    pub asked: Option<u64>,
    /// Its rank in the order you put the queue in.
    pub placed: Option<u32>,
    /// The try after a first stop at the time limit: it starts last.
    pub retry: bool,
    /// A short pass (the conflict pass, the failing-check pass): it waits after the full reviews.
    pub short: bool,
}

pub fn get(conn: &Connection, key: &str) -> Result<Option<Entry>, Failure> {
    Ok(keep::note_get(conn, KIND, key)?.and_then(|text| serde_json::from_str(&text).ok()))
}

pub fn put(conn: &mut Connection, key: &str, entry: &Entry) -> Result<(), Failure> {
    keep::note_put(
        conn,
        KIND,
        key,
        &serde_json::to_string(entry).unwrap_or_default(),
    )
}

pub fn del(conn: &mut Connection, key: &str) -> Result<(), Failure> {
    keep::note_del(conn, KIND, key)
}

pub fn all(conn: &Connection) -> Result<Vec<(String, Entry)>, Failure> {
    Ok(keep::notes(conn, KIND)?
        .into_iter()
        .filter_map(|(key, text)| Some((key, serde_json::from_str(&text).ok()?)))
        .collect())
}

/// The number of the next press that asks for a pass.
pub fn next_ask(conn: &mut Connection) -> Result<u64, Failure> {
    let next = keep::note_get(conn, ASKS, "count")?
        .and_then(|text| text.parse::<u64>().ok())
        .unwrap_or(0)
        + 1;
    keep::note_put(conn, ASKS, "count", &next.to_string())?;
    Ok(next)
}

/// The keys of `entries` in the order they start in.
pub fn in_order(mut entries: Vec<(String, Entry)>, now: i64, max_wait: i64) -> Vec<String> {
    let late = |entry: &Entry| max_wait > 0 && now - entry.at >= max_wait;
    let rank = |entry: &Entry| {
        if entry.asked.is_some() {
            0
        } else if entry.placed.is_some() {
            1
        } else if entry.short {
            5
        } else if entry.retry {
            4
        } else if late(entry) {
            2
        } else {
            3
        }
    };
    entries.sort_by_key(|(key, entry)| {
        let within = match rank(entry) {
            0 => (entry.asked.unwrap_or(0), 0),
            1 => (u64::from(entry.placed.unwrap_or(0)), 0),
            2 => (u64::try_from(entry.at).unwrap_or(0), u64::from(entry.lines)),
            _ => (u64::from(entry.lines), u64::try_from(entry.at).unwrap_or(0)),
        };
        (rank(entry), within, key.clone())
    });
    entries.into_iter().map(|(key, _)| key).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_pass_starts_after_every_full_review_but_after_none_asked_for() {
        let at = |lines, short, asked| {
            (
                format!("pr{lines}{short}{asked:?}"),
                Entry {
                    at: 100,
                    lines,
                    short,
                    asked,
                    ..Entry::default()
                },
            )
        };
        // the short pass is the smallest and the oldest, a retry waits too: it still starts after a bigger full review
        let entries = vec![
            at(1, true, None),
            at(900, false, None),
            at(500, false, Some(1)),
        ];
        let order = in_order(entries, 100, 900);
        assert_eq!(
            order,
            ["pr500falseSome(1)", "pr900falseNone", "pr1trueNone"]
        );
        // a short pass that waited past max_wait does not jump the full reviews
        let late = in_order(vec![at(1, true, None), at(900, false, None)], 100_000, 900);
        assert_eq!(late, ["pr900falseNone", "pr1trueNone"]);
    }
}
