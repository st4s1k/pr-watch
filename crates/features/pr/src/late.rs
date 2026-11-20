//! The one rule that says a key is late, for the check and for Health: the state's limit, counted in awake time, with
//! the three things only a PR knows: a PR In review is its owner's while the session beats, Fixing is yours while its
//! Auto-fix is off, and a wait of yours (Your call, Staged, Merge refused) is late past `LONG_WAIT_HOURS`.
use prw_core::config::Settings;
use prw_core::keep;
use prw_core::state::State;
use prw_core::store::Connection;
use prw_core::table::StateDef;
use prw_core::uncounted;
use prw_core::wire::Failure;

use crate::autofix::FixOwner;
use crate::engine::{pass_active, OWNER_BEAT, PR};
use crate::pr::Pr;

/// The waits of yours that Health lists once they pass `LONG_WAIT_HOURS`. Draft and Quiet are yours by choice, never late.
const LONG_WAITS: [Pr; 3] = [Pr::YourCall, Pr::Staged, Pr::MergeRefused];

/// Awake hours a wait of yours lasts before it is late (the 4 hour reminder stays as it is).
pub const LONG_WAIT_HOURS: i64 = 24;

pub struct Late<'a> {
    conn: &'a Connection,
    fix: FixOwner<'a>,
}

impl<'a> Late<'a> {
    pub fn of(conn: &'a Connection, auto_fix: bool) -> Late<'a> {
        Late {
            conn,
            fix: FixOwner::of(conn, auto_fix),
        }
    }

    /// When the session that works a PR last showed a sign of life (the session watch writes it each minute); 0 when
    /// none did.
    fn owner_beat(&self, key: &str) -> i64 {
        keep::Keep::on(self.conn)
            .note_get(OWNER_BEAT, key)
            .ok()
            .flatten()
            .and_then(|text| text.parse().ok())
            .unwrap_or(0)
    }

    /// True when `state` (a PR state's id) is a wait of yours that can be late.
    pub fn is_long_wait(state: &str) -> bool {
        Pr::parse(state).is_some_and(|pr| LONG_WAITS.contains(&pr))
    }

    /// The state `def` of `key` as the key lives it, when it has lasted past its limit at `now`; none when it has not.
    /// A PR In review with a pass coming waits on the pass, which has its own limits, and counts from the owner's last
    /// beat; Fixing is the state its Auto-fix owner lives (`FixOwner::lived`); a wait of yours is late past
    /// `LONG_WAIT_HOURS`.
    pub fn state(
        &self,
        tbl: &str,
        key: &str,
        since: i64,
        def: StateDef,
        settings: &Settings,
        now: i64,
    ) -> Result<Option<StateDef>, Failure> {
        if tbl == PR && Self::is_long_wait(def.id) {
            let long = uncounted::awake(since, now) > LONG_WAIT_HOURS * 3600;
            return Ok(long.then_some(def));
        }
        let state = self.fix.lived(tbl, key, since, def);
        let mut counted_from = since;
        if tbl == PR && Pr::parse(def.id) == Some(Pr::InReview) {
            if pass_active(self.conn, key)? {
                return Ok(None);
            }
            counted_from = since.max(self.owner_beat(key));
        }
        Ok(state.overdue(counted_from, now, settings).then_some(state))
    }
}

#[cfg(test)]
#[path = "tests/late.rs"]
mod tests;
