//! The one line to the ticket's session after PR Watch rebased its PR or left it alone, so the session never rebases the
//! same branch at once. Auto-fix's rule holds: only while the PR's Auto-fix is on, never to a session you stopped
//! telling.

use prw_core::keep;
use prw_core::log;
use prw_core::statedir::StateDir;
use prw_pr::engine::Ctx;
use prw_pr::picture::Picture;
use prw_sessions::{record, tell};

/// Tell the live plan or build session of the PR's ticket `line`. A word that did not arrive is only logged.
pub fn ticket(ctx: &Ctx, state_dir: &StateDir, picture: &Picture, line: &str) {
    let key = picture.key.as_str();
    let Some(session) = record::of_ticket(ctx.conn, &picture.ticket)
        .ok()
        .flatten()
        .filter(|session| session.state != "ended" && !tell::stopped(ctx.conn, key, &session.id))
    else {
        return;
    };
    if !keep::switch(ctx.conn, key, "auto_fix")
        .ok()
        .flatten()
        .unwrap_or(true)
    {
        return;
    }
    if let Err(why) = tell::send(state_dir, &session, line) {
        log::action(&format!(
            "{key}: the session {} was not told of the rebase: {why}",
            session.id
        ));
    }
}
