//! The flow rule `late`, read from the move log: a key whose last move put it in a state that has a limit, and that
//! stayed there past the limit, within the day. (A refused move did not happen.)
use std::collections::HashMap;
use std::path::Path;

use prw_core::table::Registry;
use prw_core::{clock, door, paths, store};

use crate::Problem;

/// Moves are looked at for a day.
pub(crate) const DAY: i64 = 24 * 3600;

/// `45 min`, `2 h`, `2 h 5 min`.
fn spent(minutes: i64) -> String {
    match (minutes / 60, minutes % 60) {
        (0, _) => format!("{minutes} min"),
        (hours, 0) => format!("{hours} h"),
        (hours, rest) => format!("{hours} h {rest} min"),
    }
}

pub fn late(state_dir: &Path, registry: &Registry) -> Vec<Problem> {
    let Ok(conn) = store::open(&paths::db(state_dir)) else {
        return Vec::new();
    };
    let now = clock::now();
    let moves = door::moves(&conn, now - DAY).unwrap_or_default();
    let last: HashMap<(&str, &str), _> = moves
        .iter()
        .filter(|one| !one.refused)
        .map(|one| ((one.tbl.as_str(), one.key.as_str()), one))
        .collect();
    let mut found: Vec<Problem> = last
        .values()
        .filter_map(|one| {
            let state = registry.table(&one.tbl)?.state(&one.to)?;
            let (limit, at) = (state.limit?, clock::parse(&one.at)?);
            let minutes = (now - at) / 60;
            (minutes > i64::from(limit)).then(|| {
                Problem::new(
                    &format!("late:{}:{}", one.tbl, one.key),
                    format!("{} {} in {}", one.tbl, one.key, state.word),
                )
                .since(
                    at,
                    &format!(
                        "{}, limit {limit} min, owner {}",
                        spent(minutes),
                        state.owner.word()
                    ),
                )
            })
        })
        .collect();
    found.sort_by(|a, b| a.id.cmp(&b.id));
    found
}
