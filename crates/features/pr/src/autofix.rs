//! Who owns a PR's Fixing: the fix session while the PR's Auto-fix is on, you while it is off (the fix session never
//! starts then, so nothing but you can move the PR on), and your own session while it holds the ticket (the fix
//! session leaves the PR to it until it stays silent for 10 minutes). A PR held by a session of yours or a claim is
//! yours too in the states whose work the hold stops (`STOPPED`), and its limit is a reminder.
use prw_core::state::State;
use prw_core::table::{Limit, Owner, StateDef};
use prw_core::uncounted;
use prw_core::wire::Failure;
use prw_core::{keep, store::Connection};

use crate::engine::PR;
use crate::pr::Pr;

/// The states, besides Fixing, whose work PR Watch's own session or rebase leaves to a holder of the PR: a held PR there
/// is the holder's, not read again at its limit. Any other state is moved by what the holder does not stop.
const STOPPED: [Pr; 3] = [Pr::BehindMain, Pr::ConflictsWithMain, Pr::CheckFailing];

/// The switch of each card (`auto_fix`).
pub const SWITCH: &str = "auto_fix";

/// When your session or a claim was first seen holding the PR (key: the PR); the fix tick keeps it while the hold lasts.
pub const HELD_SINCE: &str = "holdsince";
/// The name of whoever holds the PR: a session of yours or a claim (key: the PR); each check keeps it.
pub const HELD_BY: &str = "holdname";
/// The claim of a PR (`prw claim`): who took it (key: the PR).
pub const CLAIMED: &str = "claim";
/// Claude Code's id of the session of yours that took the claim (key: the PR): a rename of the session keeps the claim.
pub const CLAIMED_SESSION: &str = "claimsession";
/// When the fix session took the PR from its holder (key: the PR); it ends the hold for the clock.
pub const TAKEN: &str = "holdtaken";

/// Who owns Fixing for the PRs read through `conn`, with the global Auto-fix switch as `global`.
pub struct FixOwner<'a> {
    conn: &'a Connection,
    global: bool,
}

impl<'a> FixOwner<'a> {
    pub fn of(conn: &'a Connection, global: bool) -> FixOwner<'a> {
        FixOwner { conn, global }
    }

    /// Auto-fix on for `key`: the global switch and the card's own, which is off until its owner flips it.
    pub fn on(&self, key: &str) -> Result<bool, Failure> {
        Ok(self.global
            && keep::Keep::on(self.conn)
                .switch(key, SWITCH)?
                .unwrap_or(false))
    }

    /// The time kept under `kind` for `key`, when it is from the stay that began at `since` or later (an older one is
    /// from an earlier stay).
    pub(crate) fn noted(&self, kind: &str, key: &str, since: i64) -> Option<i64> {
        let at: i64 = keep::Keep::on(self.conn)
            .note_get(kind, key)
            .ok()??
            .parse()
            .ok()?;
        (at >= since).then_some(at)
    }

    /// Who the PR `key` waits on. In a state of `STOPPED`, whoever holds it (`HELD_BY`). In the Fixing stay that began
    /// at `since`: `you` while its Auto-fix is off (the fix session never starts then), else your session that holds
    /// the ticket (the fix session leaves the PR to it until the take). None: nobody holds it, or the fix session has it.
    pub fn waits_on(&self, key: &str, state: &str, since: i64) -> Option<String> {
        let state = Pr::parse(state);
        if state != Some(Pr::Fixing) {
            return state.filter(|state| STOPPED.contains(state)).and_then(|_| {
                keep::Keep::on(self.conn)
                    .note_get(HELD_BY, key)
                    .ok()
                    .flatten()
            });
        }
        if !self.on(key).unwrap_or(true) {
            return Some(Owner::You.word());
        }
        self.noted(HELD_SINCE, key, since)?;
        if self.noted(TAKEN, key, since).is_some() {
            return None;
        }
        keep::Keep::on(self.conn)
            .note_get(HELD_BY, key)
            .ok()
            .flatten()
    }

    /// The state as this one PR lives it: in `tbl`'s Fixing, whoever `waits_on` owns it, and a reminder is all its
    /// limit is; after the take the fix session's limit counts from the take, so the awake minutes of the wait on the holder are added to it.
    pub fn lived(&self, tbl: &str, key: &str, since: i64, def: StateDef) -> StateDef {
        if tbl != PR {
            return def;
        }
        if self.waits_on(key, def.id, since).is_some() {
            return StateDef {
                owner: Owner::You,
                limit: Some(Limit::Remind),
                ..def
            };
        }
        let waited = self
            .noted(TAKEN, key, since)
            .map_or(0, |at| uncounted::awake(since, at) / 60);
        StateDef {
            limit: def
                .limit
                .map(|limit| limit.later(u32::try_from(waited).unwrap_or(0))),
            ..def
        }
    }
}
