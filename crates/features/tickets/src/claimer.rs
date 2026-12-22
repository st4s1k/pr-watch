use prw_core::session::Kind;
use prw_sessions::listed::Listed;
use prw_sessions::owner::Owner;
use prw_sessions::record::Record;
use prw_store::claimed;
use prw_store::store::Db;
use prw_types::claim::{Claim, Holder};
use prw_types::clock;
use prw_types::TicketKey;
use serde_json::{json, Value};
use std::cell::OnceCell;

use crate::mysession;

#[derive(Default)]
pub struct Sessions {
    records: Vec<Record>,
    running: Vec<Listed>,
}

impl Sessions {
    pub fn naming(conn: &Db, claim: &Claim) -> Result<Self, prw_sessions::Error> {
        match claim.session() {
            Some(_) => Self::all(conn),
            None => Ok(Self::default()),
        }
    }

    fn all(conn: &Db) -> Result<Self, prw_sessions::Error> {
        let records = Record::all(conn)?;
        let running = Listed::with_mine(&records);
        Ok(Self { records, running })
    }

    pub fn claimer<'a>(&'a self, key: &'a str, claim: &'a Claim) -> Claimer<'a> {
        Claimer {
            key,
            claim,
            records: &self.records,
            running: &self.running,
        }
    }
}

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

    fn named_session(&self) -> Option<&'a str> {
        self.claim.session()?;
        Some(self.name()).filter(|name| *name != Owner::UNNAMED)
    }

    pub fn running_session(&self) -> Option<&'a Listed> {
        let name = self.named_session()?;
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
        let name = self.named_session()?;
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

    pub fn row_of(conn: &Db, key: &str) -> Option<String> {
        let ticket: TicketKey = key.parse().ok()?;
        let held = claimed::Claims(conn).holder(&ticket)?;
        let Ok(claim) = held.claim else {
            return Some(Self::unread_row());
        };
        let sessions = Sessions::all(conn).ok()?;
        Some(sessions.claimer(held.key.as_str(), &claim).row())
    }

    pub fn on_cards(conn: &Db, answer: &mut Value) {
        let sessions = OnceCell::new();
        for pr in answer["myPrs"].as_array_mut().into_iter().flatten() {
            let claim = pr["ticket"]
                .as_str()
                .filter(|ticket| !ticket.is_empty())
                .and_then(|ticket| Self::card_in(conn, ticket, &sessions));
            pr["ticketClaim"] = claim.unwrap_or(Value::Null);
        }
    }

    pub fn card_of(conn: &Db, ticket: &str) -> Option<Value> {
        Self::card_in(conn, ticket, &OnceCell::new())
    }

    fn card_in(conn: &Db, ticket: &str, sessions: &OnceCell<Option<Sessions>>) -> Option<Value> {
        let ticket: TicketKey = ticket.parse().ok()?;
        let held = claimed::Claims(conn).holder(&ticket)?;
        let Ok(claim) = held.claim else {
            let name = claimed::Claims::UNREAD_HOLDER;
            return Some(Self::card(&held.key, name, &Self::unread_row()));
        };
        if claim.own().is_some() {
            return None;
        }
        let claimer = sessions
            .get_or_init(|| Sessions::all(conn).ok())
            .as_ref()?
            .claimer(held.key.as_str(), &claim);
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
        Some(Self::card(&held.key, name, &line))
    }

    fn card(held: &TicketKey, name: &str, line: &str) -> Value {
        json!({
            "key": held,
            "name": name,
            "line": line,
            "closed": format!("claimed by {name}"),
            "hover": format!("Claimed by {name}. Claim hands it to PR Watch."),
        })
    }

    fn unread_row() -> String {
        format!(
            "Claimed by {} · the claim cannot be read",
            claimed::Claims::UNREAD_HOLDER
        )
    }
}

#[cfg(test)]
#[path = "tests/claimer.rs"]
mod tests;
