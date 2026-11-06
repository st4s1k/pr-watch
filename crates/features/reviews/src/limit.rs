//! The day's limit: how many passes started today (the local day), counted when one starts.
use prw_core::keep;
use prw_core::store::Connection;
use prw_core::wire::Failure;

use crate::time;

const KIND: &str = "started-day";

/// Passes started on the local day `now` is in.
pub fn today(conn: &Connection, now: i64) -> Result<u32, Failure> {
    Ok(keep::note_get(conn, KIND, &time::day(now))?
        .and_then(|text| text.parse().ok())
        .unwrap_or(0))
}

/// One more pass started today.
pub fn count(conn: &mut Connection, now: i64) -> Result<(), Failure> {
    let day = time::day(now);
    let was = today(conn, now)?;
    keep::note_put(conn, KIND, &day, &(was + 1).to_string())
}
