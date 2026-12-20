use prw_core::config::Settings;
use prw_core::state::State;
use prw_core::table::StateDef;
use prw_store::keep;
use prw_store::pass::Pass;
use prw_store::store::Db;
use prw_types::failure::Failure;
use prw_types::uncounted;

use crate::autofix::FixOwner;
use crate::engine::{OWNER_BEAT, PR};
use crate::pr::Pr;

const LONG_WAITS: [Pr; 3] = [Pr::YourCall, Pr::Staged, Pr::MergeRefused];

pub const LONG_WAIT_HOURS: i64 = 24;

pub struct Late<'a> {
    conn: &'a Db,
    fix: FixOwner<'a>,
}

impl<'a> Late<'a> {
    pub fn of(conn: &'a Db, auto_fix: bool) -> Late<'a> {
        Late {
            conn,
            fix: FixOwner::of(conn, auto_fix),
        }
    }

    fn owner_beat(&self, key: &str) -> i64 {
        keep::Keep::on(self.conn)
            .note_get(OWNER_BEAT, key)
            .ok()
            .flatten()
            .and_then(|text| text.parse().ok())
            .unwrap_or(0)
    }

    pub fn is_long_wait(state: &str) -> bool {
        Pr::parse(state).is_some_and(|pr| LONG_WAITS.contains(&pr))
    }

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
            if Pass::kept(self.conn, key)? == Some(Pass::Paused) {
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
