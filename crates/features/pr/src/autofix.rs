use prw_core::state::State;
use prw_core::table::{Limit, Owner, StateDef};
use prw_store::keep;
use prw_store::store::Db;
use prw_types::failure::Failure;
use prw_types::uncounted;
use prw_types::TicketKey;

use crate::engine::PR;
use crate::pr::Pr;

const STOPPED: [Pr; 3] = [Pr::BehindMain, Pr::ConflictsWithMain, Pr::CheckFailing];

pub const SWITCH: &str = "auto_fix";

pub const HELD_SINCE: &str = "holdsince";
pub const HELD_BY: &str = "holdname";
pub const CLAIMED: &str = "claim";
pub const CLAIMED_SESSION: &str = "claimsession";
pub const TAKEN: &str = "holdtaken";
pub const MAC_FAULT: &str = "macfault";

pub struct FixOwner<'a> {
    conn: &'a Db,
    global: bool,
}

impl<'a> FixOwner<'a> {
    pub fn of(conn: &'a Db, global: bool) -> FixOwner<'a> {
        FixOwner { conn, global }
    }

    pub fn taken(conn: &Db, key: &str) -> Result<Option<i64>, Failure> {
        Ok(keep::Keep::on(conn)
            .note_get(TAKEN, key)?
            .and_then(|at| at.parse::<i64>().ok()))
    }

    pub fn set_taken(conn: &Db, key: &str, at: i64) -> Result<(), Failure> {
        keep::Keep::on(conn).note_put(TAKEN, key, &at.to_string())
    }

    pub fn clear_taken(conn: &Db, key: &str) -> Result<(), Failure> {
        keep::Keep::on(conn).note_del(TAKEN, key)
    }

    pub fn set_mac_fault(conn: &Db, key: &str, at: i64, said: &str) -> Result<(), Failure> {
        keep::Keep::on(conn).note_put(MAC_FAULT, key, &format!("{at}\t{said}"))
    }

    pub fn unsay_mac_fault(conn: &Db, key: &str) -> Result<(), Failure> {
        let kept = keep::Keep::on(conn);
        match kept.note_get(MAC_FAULT, key)? {
            Some(note) => kept.note_put(MAC_FAULT, key, Self::stamped(&note).0),
            None => Ok(()),
        }
    }

    pub fn mac_fault(&self, key: &str, since: i64) -> Result<Option<String>, Failure> {
        if self.noted(MAC_FAULT, key, since).is_none() {
            return Ok(None);
        }
        let note = keep::Keep::on(self.conn).note_get(MAC_FAULT, key)?;
        Ok(note
            .map(|note| Self::stamped(&note).1.to_string())
            .filter(|said| !said.is_empty()))
    }

    fn stamped(note: &str) -> (&str, &str) {
        note.split_once('\t').unwrap_or((note, ""))
    }

    pub fn clear_held_by(conn: &Db, key: &str) -> Result<(), Failure> {
        keep::Keep::on(conn).note_del(HELD_BY, key)
    }

    pub fn took_ticket(conn: &Db, ticket: Option<&TicketKey>) -> bool {
        let Some(ticket) = ticket else {
            return false;
        };
        if prw_store::claimed::Claims(conn).holder(ticket).is_some() {
            return false;
        }
        [
            Some(ticket.clone()),
            prw_store::claimed::Claims(conn).story_of(ticket),
        ]
        .into_iter()
        .flatten()
        .any(|key| {
            keep::Keep::on(conn)
                .note_get(TAKEN, key.as_str())
                .ok()
                .flatten()
                .is_some()
        })
    }

    pub fn on(&self, key: &str) -> Result<bool, Failure> {
        Ok(self.global
            && keep::Keep::on(self.conn)
                .switch(key, SWITCH)?
                .unwrap_or(false))
    }

    pub(crate) fn noted(&self, kind: &str, key: &str, since: i64) -> Option<i64> {
        let note = keep::Keep::on(self.conn).note_get(kind, key).ok()??;
        let at: i64 = Self::stamped(&note).0.parse().ok()?;
        (at >= since).then_some(at)
    }

    pub fn waits_on(&self, key: &str, state: &str, since: i64) -> Option<String> {
        let state = Pr::parse(state);
        if state != Some(Pr::Fixing) {
            return state
                .filter(|state| STOPPED.contains(state))
                .filter(|_| self.noted(TAKEN, key, since).is_none())
                .and_then(|_| {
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
        let waited = [TAKEN, MAC_FAULT]
            .into_iter()
            .filter_map(|kind| self.noted(kind, key, since))
            .max()
            .map_or(0, |at| uncounted::awake(since, at) / 60);
        StateDef {
            limit: def
                .limit
                .map(|limit| limit.later(u32::try_from(waited).unwrap_or(0))),
            ..def
        }
    }
}

#[cfg(test)]
#[path = "tests/autofix.rs"]
mod tests;
