use prw_core::claim::{Claim, Holder};
use prw_core::claimed;
use prw_core::session::Kind;
use prw_core::store::Connection;
use prw_sessions::listed::Listed;
use prw_sessions::owner::Owner;
use prw_sessions::record::Record;

use crate::mysession;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Live {
    pub working: bool,
    pub since: i64,
}

pub struct Claimer<'a> {
    pub key: &'a str,
    pub claim: &'a Claim,
    pub records: &'a [Record],
    pub running: &'a [Listed],
}

impl<'a> Claimer<'a> {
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

    pub fn running_session(&self) -> Option<&'a Listed> {
        if !matches!(self.claim.holder, Holder::Session(_)) {
            return None;
        }
        let name = self.name();
        if name == Owner::UNNAMED {
            return None;
        }
        self.running
            .iter()
            .find(|one| Owner::called(one) == name)
            .or_else(|| {
                let claude = self
                    .records
                    .iter()
                    .find(|one| one.id == name && one.state != "ended" && !one.claude.is_empty())
                    .map(|one| one.claude.as_str())?;
                self.running.iter().find(|one| one.session == claude)
            })
    }

    pub fn live(&self) -> Option<Live> {
        if !matches!(self.claim.holder, Holder::Session(_)) {
            return None;
        }
        let name = self.name();
        if name == Owner::UNNAMED {
            return None;
        }
        if let Some(one) = self.running_session() {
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

    pub fn row_of(conn: &Connection, key: &str) -> Option<String> {
        let claims = claimed::Claims(conn);
        let held = claims.holder(key)?;
        let claim = claims.kept(&held)?;
        let records = Record::all(conn).ok()?;
        let running = Listed::with_mine(&records);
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
