//! A private review with nothing left to answer closes its session at the next check, so it gives its place back. One
//! with open findings stays open for `reap` (`stay_open_minutes`) and is closed here the moment its last finding is
//! marked. A session whose terminal is open, or that works on a message since its pass ended, stays.
use std::path::Path;

use prw_core::session::client;
use prw_core::wire::{refused, Failure};
use prw_core::{keep, log};
use prw_pr::engine::Ctx;
use prw_pr::items;
use prw_sessions::{end, record};

/// When the private pass of a PR ended, as seconds.
const ENDED: &str = "private-ended";

/// The private pass of `key` ended now.
pub fn pass_ended(ctx: &mut Ctx, key: &str) -> Result<(), Failure> {
    keep::note_put(ctx.conn, ENDED, key, &ctx.now.to_string())
}

/// A new private pass starts: the last one's end no longer counts.
pub fn pass_began(ctx: &mut Ctx, key: &str) -> Result<(), Failure> {
    keep::note_del(ctx.conn, ENDED, key)
}

/// A session that stays open: its terminal is open, or it works on a message since its pass ended at `ended`.
fn held(state_dir: &Path, session: &record::Record, ended: i64) -> bool {
    let busy = matches!(session.state.as_str(), "working" | "waits_for_approval")
        && session.event_at > ended;
    busy || client::info(state_dir, &session.host).is_ok_and(|info| info["attached"] == true)
}

/// Closes `session`, the older review session of `key`, for the newer pass that is about to start. Not when it is a
/// fix, conflict or check session, or when it is held (see `held`). True when it is closed.
pub fn replace(ctx: &mut Ctx, state_dir: &Path, key: &str, id: &str) -> Result<bool, Failure> {
    let Some(session) = record::get(ctx.conn, id)
        .map_err(refused)?
        .filter(|session| session.kind == "review" && session.pr == key)
    else {
        return Ok(false);
    };
    let ended = keep::note_get(ctx.conn, ENDED, key)?
        .and_then(|at| at.parse::<i64>().ok())
        .unwrap_or_default();
    if held(state_dir, &session, ended) {
        return Ok(false);
    }
    end::close(ctx.conn, state_dir, &session).map_err(refused)?;
    log::action(&format!("{key}: {id} closed: replaced by a newer review"));
    Ok(true)
}

/// Closes the session of `key` if its private pass ended with nothing left to answer.
pub fn check(ctx: &mut Ctx, state_dir: &Path, key: &str) -> Result<(), Failure> {
    let Some(ended) = keep::note_get(ctx.conn, ENDED, key)?.and_then(|at| at.parse::<i64>().ok())
    else {
        return Ok(());
    };
    let Some(session) = record::of_pr(ctx.conn, key)
        .map_err(refused)?
        .filter(|session| session.kind == "review")
    else {
        return Ok(());
    };
    // a pass that ended before this session began is an earlier one
    if ended < session.began {
        return Ok(());
    }
    if held(state_dir, &session, ended)
        || !ctx.picture(key)?.mine
        || items::open_findings(ctx, key)? > 0
    {
        return Ok(());
    }
    end::close(ctx.conn, state_dir, &session).map_err(refused)?;
    log::action(&format!("{key}: {} closed: nothing to answer", session.id));
    Ok(())
}

/// `check` for every PR whose private pass ended and whose session still runs.
pub fn run(ctx: &mut Ctx, state_dir: &Path) -> Result<(), Failure> {
    for session in record::live(ctx.conn).map_err(refused)? {
        if session.kind == "review" && !session.pr.is_empty() {
            check(ctx, state_dir, &session.pr)?;
        }
    }
    Ok(())
}
