//! The one rule that says a key is late, for the check and for Health: the state's limit, counted in awake time, with
//! the two things only a PR knows: a PR In review is its owner's while the session beats, and Fixing is yours while
//! its Auto-fix is off.
use prw_core::config::Settings;
use prw_core::keep;
use prw_core::state::State;
use prw_core::store::Connection;
use prw_core::table::StateDef;
use prw_core::wire::Failure;

use crate::autofix::FixOwner;
use crate::engine::{pass_active, OWNER_BEAT, PR};
use crate::pr::Pr;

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

    /// The state `def` of `key` as the key lives it, when it has lasted past its limit at `now`; none when it has not.
    /// A PR In review with a pass coming waits on the pass, which has its own limits, and counts from the owner's last
    /// beat; Fixing is the state its Auto-fix owner lives (`FixOwner::lived`).
    pub fn state(
        &self,
        tbl: &str,
        key: &str,
        since: i64,
        def: StateDef,
        settings: &Settings,
        now: i64,
    ) -> Result<Option<StateDef>, Failure> {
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
