//! The limits of Settings › Usage in front of a session's start: PR Watch's sessions as the usage feature counts them,
//! and the one check every kind of session passes before it starts (your own chat never waits).
use std::path::Path;

use prw_core::store::Connection;
use prw_core::wire::Failure;
use prw_guard::Kind;
use prw_usage::Pass;

use crate::record;

/// Every session PR Watch started, live or ended (one of yours is not its pass).
pub fn passes(conn: &Connection) -> Result<Vec<Pass>, Failure> {
    let all = record::all(conn).map_err(prw_core::wire::usage)?;
    Ok(all
        .into_iter()
        .filter(|session| session.kind != crate::mine::KIND)
        .map(|session| Pass {
            kind: session.kind,
            claude: session.claude,
            began: session.since,
            live: session.state != "ended",
            // a stop leaves no end: only a session that said it was done has an end to count
            ended: (session.state == "ended" && session.event == "end").then_some(session.event_at),
        })
        .collect())
}

/// The check's hook: keeps the next point of PR Watch's use of the week for the Usage chart. A failure is logged, never
/// a failed check.
pub fn keep_series(conn: &mut Connection, state_dir: &Path, now: i64) {
    let kept =
        passes(conn).and_then(|passes| prw_usage::series::keep(conn, state_dir, now, &passes));
    if let Err(why) = kept {
        prw_core::log::action(&format!("usage chart: {}", why.line));
    }
}

/// Why a session of `kind` may not start now: the sentence that says which limit holds it and until about when.
pub fn held(
    conn: &mut Connection,
    state_dir: &Path,
    kind: Kind,
    now: i64,
) -> Result<Option<String>, String> {
    if kind == Kind::Chat {
        return Ok(None);
    }
    let passes = passes(conn).map_err(|why| why.line)?;
    let held = prw_usage::hold::check(conn, state_dir, kind.spec().name, now, &passes)
        .map_err(|why| why.line)?;
    Ok(held.map(|held| prw_usage::refusal(&held, now)))
}
