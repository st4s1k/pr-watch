use prw_core::session::Kind;
use prw_sessions::listed::Listed;
use prw_sessions::owner::Owner;
use prw_sessions::record::Record;
use prw_store::claimed;
use prw_store::store::Connection;
use prw_types::claim::{Claim, Holder};
use prw_types::clock;
use serde_json::{json, Value};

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
                .filter(|one| one.kind == Kind::Mine && one.key.to_string() == key)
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
                    .find(|one| {
                        one.id.as_str() == name
                            && one.state != "ended"
                            && one.conversation.is_some()
                    })
                    .and_then(|one| {
                        one.conversation
                            .as_ref()
                            .map(prw_types::ConversationId::as_str)
                    })?;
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
            .find(|one| one.id.as_str() == name && one.state != "ended")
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
        let ticket: prw_types::TicketKey = key.parse().ok()?;
        let claims = claimed::Claims(conn);
        let held = claims.holder(&ticket)?;
        let claim = claims.kept(&held)?;
        let records = Record::all(conn).ok()?;
        let running = Listed::with_mine(&records);
        Some(
            Claimer {
                key: held.as_str(),
                claim: &claim,
                records: &records,
                running: &running,
            }
            .row(),
        )
    }

    pub fn card_of(conn: &Connection, ticket: &str) -> Option<Value> {
        let ticket: prw_types::TicketKey = ticket.parse().ok()?;
        let claims = claimed::Claims(conn);
        let held = claims.holder(&ticket)?;
        let claim = claims.kept(&held)?;
        if claim.own().is_some() {
            return None;
        }
        let records = Record::all(conn).ok()?;
        let running = Listed::with_mine(&records);
        let claimer = Claimer {
            key: held.as_str(),
            claim: &claim,
            records: &records,
            running: &running,
        };
        let name = claimer.name();
        let line = match (&claim.holder, claimer.live()) {
            (Holder::Tool(_) | Holder::Terminal, _) => format!("Claimed by {name}"),
            (_, None) if name == Owner::UNNAMED => format!("Claimed by {name}"),
            (
                _,
                Some(Live {
                    working: true,
                    since,
                }),
            ) => {
                format!(
                    "Claimed by {name} · working since {}",
                    clock::local_time(since)
                )
            }
            (
                _,
                Some(Live {
                    working: false,
                    since,
                }),
            ) => {
                format!(
                    "Claimed by {name} · idle since {}",
                    clock::local_time(since)
                )
            }
            (_, None) => format!("Claimed by {name} · not running"),
        };
        Some(json!({
            "key": held,
            "name": name,
            "line": line,
            "closed": format!("claimed by {name}"),
            "hover": format!("Claimed by {name}. Claim hands it to PR Watch."),
        }))
    }
}

#[cfg(test)]
#[path = "tests/claimer.rs"]
mod tests;
