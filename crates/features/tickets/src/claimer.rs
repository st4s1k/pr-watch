//! Who holds a claim and what that holder does now: the words of a claimed row ("Claimed by ORD-034-orders · idle").
//! The name comes from the claim; whether the session works comes from the sessions of yours that run and PR Watch's own
//! records. A tool or a terminal has no session to ask.
use prw_core::claim::{Claim, Holder};
use prw_core::claimed;
use prw_core::session::Kind;
use prw_core::store::Connection;
use prw_sessions::listed::Listed;
use prw_sessions::owner::Owner;
use prw_sessions::record::Record;

use crate::mysession;

/// What a holder's session does now, and since when (seconds).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Live {
    pub working: bool,
    pub since: i64,
}

/// A claim of `key`, with the sessions that may hold it: PR Watch's `records`, yours that `running`.
pub struct Claimer<'a> {
    pub key: &'a str,
    pub claim: &'a Claim,
    pub records: &'a [Record],
    pub running: &'a [Listed],
}

impl<'a> Claimer<'a> {
    /// The holder's name. "Start in my session" is the session that opened for the ticket: its newest record's id.
    pub fn name(&self) -> &'a str {
        let (claim, records, key) = (self.claim, self.records, self.key);
        match &claim.holder {
            Holder::Session(by) if by == mysession::BY => records
                .iter()
                .filter(|one| one.kind == Kind::Mine && one.key == key)
                .max_by_key(|one| one.began)
                .map_or(by.as_str(), |one| one.id.as_str()),
            Holder::Session(_) | Holder::Tool(_) | Holder::Terminal | Holder::Own { .. } => {
                claim.name()
            }
        }
    }

    /// What the holder's session does now; none for a tool, a terminal or an own task, for a session with no name (any
    /// unnamed session would match) and for a session that runs nowhere. A session of yours that runs says busy or
    /// idle; a record of PR Watch's that has not ended is working only in its state "working", else idle.
    pub fn live(&self) -> Option<Live> {
        if !matches!(self.claim.holder, Holder::Session(_)) {
            return None;
        }
        let name = self.name();
        if name == Owner::UNNAMED {
            return None;
        }
        if let Some(one) = self.running.iter().find(|one| Owner::called(one) == name) {
            return Some(Live {
                working: one.busy,
                since: one.updated,
            });
        }
        self.records
            .iter()
            .find(|one| one.id == name && one.state != "ended")
            .map(|one| Live {
                working: one.state == "working",
                since: one.since,
            })
    }

    /// The row's words: "Claimed by ORD-034-orders · idle", "· working" or "· not running"; a tool, a terminal or an
    /// unnamed session only says who.
    pub fn row(&self) -> String {
        let name = self.name();
        match (&self.claim.holder, self.live()) {
            (Holder::Tool(_) | Holder::Terminal, _) => format!("Claimed by {name}"),
            (_, None) if name == Owner::UNNAMED => format!("Claimed by {name}"),
            (_, Some(Live { working: true, .. })) => format!("Claimed by {name} · working"),
            (_, Some(_)) => format!("Claimed by {name} · idle"),
            (_, None) => format!("Claimed by {name} · not running"),
        }
    }

    /// The row of the claim that holds `key` (its own, or its story's); none when nobody is on it.
    pub fn row_of(conn: &Connection, key: &str) -> Option<String> {
        let claims = claimed::Claims(conn);
        let held = claims.holder(key)?;
        let claim = claims.kept(&held)?;
        let records = Record::all(conn).ok()?;
        let running = Listed::yours(&records);
        Some(
            Claimer {
                key: &held,
                claim: &claim,
                records: &records,
                running: &running,
            }
            .row(),
        )
    }
}

#[cfg(test)]
#[path = "tests/claimer.rs"]
mod tests;
