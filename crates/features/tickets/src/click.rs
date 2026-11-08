//! A click of My tickets is one move by you, written through the door with the version of the ticket's step the page
//! showed. A click that read another version is refused with one line and nothing moves.
use prw_core::door::{self, Call};
use prw_core::store::Connection;
use prw_core::table::Registry;

use crate::event::StepEvent;
use crate::flow::TABLE;

pub const STALE: &str = "This ticket changed: reload";

/// The version a click carries: a number, or the text of one. Anything else read nothing the table has.
fn version_of(sent: &serde_json::Value) -> Option<i64> {
    sent.as_i64().or_else(|| sent.as_str()?.trim().parse().ok())
}

/// The version a click pinned: none when it sent none (a script or a test), the kept one when it matches. A click
/// that read another version is refused as stale.
pub fn pinned(
    conn: &Connection,
    key: &str,
    version: &serde_json::Value,
) -> Result<Option<i64>, String> {
    if version.is_null() {
        return Ok(None);
    }
    let read = version_of(version).ok_or(STALE)?;
    let kept = door::read(conn, TABLE, key)
        .ok()
        .flatten()
        .map_or(0, |kept| kept.version);
    if read == kept {
        Ok(Some(read))
    } else {
        Err(STALE.into())
    }
}

/// `event` on `key`'s step as you: (ok, the line when not). A click with no version moves on whatever is kept; one with
/// a version that is not the kept one is refused as stale.
pub fn press(
    reg: &Registry,
    conn: &mut Connection,
    (key, event): (&str, StepEvent),
    version: &serde_json::Value,
    now: i64,
) -> (bool, String) {
    let pinned = match pinned(conn, key, version) {
        Ok(pinned) => pinned,
        Err(line) => return (false, line),
    };
    let call = Call {
        tbl: TABLE,
        key,
        event: event.as_str(),
        by: "you",
        version: pinned,
        why: Some("pressed on My tickets"),
        job_kind: None,
    };
    match door::move_key(conn, reg, &call, now) {
        Ok(_) => {
            if event == StepEvent::BuildIt {
                crate::mirror::built(conn, key, "you", now);
            }
            (true, String::new())
        }
        Err(failure) => (false, failure.line),
    }
}
