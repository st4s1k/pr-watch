//! The limits of Settings › Usage in front of a session's start: PR Watch's sessions as the usage feature counts them,
//! and the one check every kind of session passes before it starts (your own chat never waits).

use prw_core::check::Round;
use prw_core::session::Kind;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::wire::Failure;
use prw_usage::Pass;

use crate::record;

/// Every session PR Watch started, live or ended (one of yours is not its pass).
pub fn passes(conn: &Connection) -> Result<Vec<Pass>, Failure> {
    let all = record::all(conn).map_err(prw_core::wire::usage)?;
    Ok(all
        .into_iter()
        .filter(|session| session.kind != Kind::Mine)
        .map(|session| Pass {
            kind: session.kind.word().into(),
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
pub(crate) fn keep_series(round: &mut Round) {
    let kept = passes(round.conn).and_then(|passes| {
        prw_usage::series::keep(round.conn, round.state_dir, round.now, &passes)
    });
    if let Err(why) = kept {
        prw_core::log::action(&format!("usage chart: {}", why.line));
    }
}

/// Why a session of `kind` may not start now: the sentence that says which limit holds it and until about when.
pub fn held(
    conn: &mut Connection,
    state_dir: &StateDir,
    kind: Kind,
    now: i64,
) -> Result<Option<String>, String> {
    let passes = passes(conn).map_err(|why| why.line)?;
    let held = prw_usage::hold::check(conn, state_dir, kind.word(), now, &passes)
        .map_err(|why| why.line)?;
    Ok(held.map(|held| prw_usage::refusal(&held, now)))
}
