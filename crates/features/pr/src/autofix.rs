//! Who owns a PR's Fixing: the fix session while the PR's Auto-fix is on, you while it is off (the fix session never
//! starts then, so nothing but you can move the PR on), and your own session while it holds the ticket (the fix
//! session leaves the PR to it until it stays silent for 10 minutes).
use prw_core::state::State;
use prw_core::table::{Owner, StateDef};
use prw_core::wire::Failure;
use prw_core::{keep, store::Connection};

use crate::engine::{Ctx, PR};
use crate::pr::Pr;

/// The switch of each card (`auto_fix`).
pub const SWITCH: &str = "auto_fix";

/// Auto-fix on for `key`: the global switch and the card's own, which is off until its owner flips it.
pub fn on(conn: &Connection, global: bool, key: &str) -> Result<bool, Failure> {
    Ok(global && keep::switch(conn, key, SWITCH)?.unwrap_or(false))
}

/// When your session was first seen holding the PR (key: the PR); the fix tick keeps it while the hold lasts.
pub const HELD_SINCE: &str = "holdsince";
/// The name of the session that holds the PR (key: the PR).
pub const HELD_BY: &str = "holdname";
/// When the fix session took the PR from its holder (key: the PR); it ends the hold for the clock.
pub const TAKEN: &str = "holdtaken";

/// The time kept under `kind` for `key`, when it is from the stay that began at `since` or later (an older one is
/// from an earlier stay).
fn noted(conn: &Connection, kind: &str, key: &str, since: i64) -> Option<i64> {
    let at: i64 = keep::note_get(conn, kind, key).ok()??.parse().ok()?;
    (at >= since).then_some(at)
}

impl Ctx<'_> {
    /// Whether the fix session took the PR `key` in the stay that began at `since`.
    pub fn fix_took(&self, key: &str, since: i64) -> bool {
        noted(self.conn, TAKEN, key, since).is_some()
    }
}

/// Who the open work of the PR `key` waits on, in the Fixing stay that began at `since`: `you` while its Auto-fix is
/// off (the fix session never starts then), else your session that holds the ticket (the fix session leaves the PR
/// to it until the take). None: the fix session has it.
pub fn waits_on(
    conn: &Connection,
    global: bool,
    (key, state, since): (&str, &str, i64),
) -> Option<String> {
    if Pr::parse(state) != Some(Pr::Fixing) {
        return None;
    }
    if !on(conn, global, key).unwrap_or(true) {
        return Some(Owner::You.word());
    }
    noted(conn, HELD_SINCE, key, since)?;
    if noted(conn, TAKEN, key, since).is_some() {
        return None;
    }
    keep::note_get(conn, HELD_BY, key).ok().flatten()
}

/// The state as this one PR lives it: in `tbl`'s Fixing, whoever `waits_on` owns it with no time limit; after the
/// take the fix session's limit counts from the take, so the wait on the holder is added to it.
pub fn lived(
    conn: &Connection,
    global: bool,
    (tbl, key, since): (&str, &str, i64),
    def: StateDef,
) -> StateDef {
    if tbl != PR {
        return def;
    }
    if waits_on(conn, global, (key, def.id, since)).is_some() {
        return StateDef {
            owner: Owner::You,
            limit: None,
            ..def
        };
    }
    let waited = noted(conn, TAKEN, key, since).map_or(0, |at| (at - since) / 60);
    StateDef {
        limit: def
            .limit
            .map(|minutes| minutes + u32::try_from(waited).unwrap_or(0)),
        ..def
    }
}
