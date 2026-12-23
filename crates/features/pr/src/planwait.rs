use prw_core::cli::reset::Reset;
use prw_store::door;
use prw_store::keep;
use prw_store::store::Db;
use prw_types::failure::{usage, Failure};

use crate::engine::PR;

pub const NOTE: &str = "plan-wait";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlanWait {
    pub noted: i64,
    pub until: i64,
    pub guessed: bool,
}

impl PlanWait {
    pub fn read(conn: &Db, key: &str) -> Result<Option<PlanWait>, Failure> {
        let Some(raw) = keep::Keep::on(conn).note_get(NOTE, key)? else {
            return Ok(None);
        };
        Self::parse(&raw)
            .map(Some)
            .ok_or_else(|| usage(format!("plan-wait note for {key} cannot be read")))
    }

    pub fn keep(conn: &Db, key: &str, now: i64, reset: Reset) -> Result<(), Failure> {
        let state_since = door::Kept::read(conn, PR, key)?.map_or(0, |kept| kept.since);
        if let Some(prev) = Self::read(conn, key)?.filter(|wait| wait.noted >= state_since) {
            match reset {
                Reset::Guessed(_) => return Ok(()),
                Reset::Named(until) if !prev.guessed && prev.until >= until => return Ok(()),
                Reset::Named(_) => {}
            }
        }
        let wait = PlanWait {
            noted: now,
            until: reset.at(),
            guessed: matches!(reset, Reset::Guessed(_)),
        };
        keep::Keep::on(conn).note_put(NOTE, key, &wait.format())
    }

    pub fn clear(conn: &Db, key: &str) -> Result<(), Failure> {
        keep::Keep::on(conn).note_del(NOTE, key)
    }

    fn format(self) -> String {
        let kind = if self.guessed { "guessed" } else { "named" };
        format!("{}\t{}\t{kind}", self.noted, self.until)
    }

    fn parse(raw: &str) -> Option<PlanWait> {
        let mut parts = raw.split('\t');
        let noted = parts.next()?.parse().ok()?;
        let until = parts.next()?.parse().ok()?;
        let guessed = match parts.next()? {
            "named" => false,
            "guessed" => true,
            _ => return None,
        };
        parts.next().is_none().then_some(PlanWait {
            noted,
            until,
            guessed,
        })
    }
}
