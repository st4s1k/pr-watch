use prw_core::config::Settings;
use prw_core::state::State;
use prw_core::table::StateDef;
use prw_store::door::{Kept, MoveRow};
use prw_store::pass::Pass;
use prw_store::power::Power;
use prw_store::store::Db;
use prw_types::failure::Failure;
use prw_types::prkey::PrKey;
use prw_types::settings::hours_began;
use prw_types::uncounted;

use crate::autofix::FixOwner;
use crate::engine::{Beats, PR};
use crate::planwait::PlanWait;
use crate::pr::Pr;

const LONG_WAITS: [Pr; 3] = [Pr::YourCall, Pr::Staged, Pr::MergeRefused];

pub const LONG_WAIT_HOURS: i64 = 24;

pub const STEP: &str = "step";

const QUESTION: &str = "question";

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

    pub fn is_long_wait(state: &str) -> bool {
        Pr::parse(state).is_some_and(|pr| LONG_WAITS.contains(&pr))
    }

    pub fn passed_long_wait(since: i64, now: i64) -> bool {
        uncounted::awake(since, now) > LONG_WAIT_HOURS * 3600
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
        if tbl == STEP && def.limit.is_some_and(|limit| limit.rereads()) {
            let counted_from = self.step_counted_from(key, since)?;
            return Ok(counted_from
                .filter(|from| def.overdue(*from, now, settings))
                .map(|_| def));
        }
        if tbl == PR && Self::is_long_wait(def.id) {
            return Ok(Self::passed_long_wait(since, now).then_some(def));
        }
        if tbl == PR && def.id == Pr::WaitingForGate.id() {
            return Ok(None);
        }
        let state = self.fix.lived(tbl, key, since, def);
        let counted_from = match Pr::parse(def.id).filter(|_| tbl == PR) {
            Some(Pr::InReview) => self.review_waits_from(key, since)?,
            Some(Pr::Merging) => match self.merge_turn_from(key, since)? {
                Some(turn) => self.checks_wait_from(turn, settings, now)?,
                None => None,
            },
            Some(Pr::BehindMain) => self.checks_wait_from(since, settings, now)?,
            Some(_)
                if state
                    .owner
                    .session()
                    .is_some_and(|kind| kind.waits_for_plan() && !kind.on_ticket()) =>
            {
                self.plan_wait_from(key, since, now)?
            }
            _ => Some(since),
        };
        Ok(counted_from
            .is_some_and(|from| state.overdue(from, now, settings))
            .then_some(state))
    }

    fn plan_wait_from(&self, key: &str, since: i64, now: i64) -> Result<Option<i64>, Failure> {
        let Some(wait) = PlanWait::read(self.conn, key)? else {
            return Ok(Some(since));
        };
        if wait.noted < since {
            return Ok(Some(since));
        }
        if now < wait.until {
            return Ok(None);
        }
        Ok(Some(since.max(wait.until)))
    }

    fn merge_turn_from(&self, key: &str, since: i64) -> Result<Option<i64>, Failure> {
        let repo = format!("{}#", PrKey::repo_of(key).unwrap_or(key));
        let ahead = repo.as_str()..key;
        let merging = Pr::Merging.id();
        let waits = Kept::table(self.conn, PR)?.iter().any(|(other, kept)| {
            other.starts_with(ahead.start)
                && other.as_str() < ahead.end
                && kept.state == merging
                && !kept.parked
        });
        if waits {
            return Ok(None);
        }
        let turn = MoveRow::last_left(self.conn, PR, merging, &ahead)?;
        Ok(Some(turn.map_or(since, |turn| since.max(turn))))
    }

    fn checks_wait_from(
        &self,
        since: i64,
        settings: &Settings,
        now: i64,
    ) -> Result<Option<i64>, Failure> {
        if !settings.working_at(now) {
            return Ok(None);
        }
        let hours = hours_began(settings.working_hours(), now);
        let checks = Power::checks_since(self.conn)?;
        Ok([Some(since), hours, checks].into_iter().flatten().max())
    }

    fn review_waits_from(&self, key: &str, since: i64) -> Result<Option<i64>, Failure> {
        let quiet_from = since.max(Beats::new(self.conn).of_owner(key));
        let Some(pass) = Kept::read(self.conn, Pass::TABLE, key)? else {
            return Ok(Some(quiet_from));
        };
        Ok(match Pass::parse(&pass.state) {
            Some(Pass::Queued | Pass::Running | Pass::Paused) => None,
            Some(Pass::Ending) => Some(quiet_from),
            Some(Pass::Ended) | None => Some(quiet_from.max(pass.since)),
        })
    }

    fn step_counted_from(&self, key: &str, since: i64) -> Result<Option<i64>, Failure> {
        let question = Kept::read(self.conn, QUESTION, key)?.filter(|kept| kept.since >= since);
        Ok(match question {
            Some(kept) if kept.state == "asked" => None,
            Some(kept) if kept.state == "answered" => Some(kept.since),
            _ => Some(since),
        })
    }
}

#[cfg(test)]
#[path = "tests/late.rs"]
mod tests;
