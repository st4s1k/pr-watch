use prw_sessions::listed::Listed;
use prw_sessions::record::Record;
use prw_store::claimed;
use prw_store::store::Db;
use prw_types::claim::{Claim, Holder};
use prw_types::clock;
use prw_types::TicketKey;
use serde_json::{json, Value};

use crate::claimer::{Claimer, Live};
use crate::claims::Claims;
use crate::prs::Pr;
use crate::Error;

pub struct ClaimAsk;

impl ClaimAsk {
    fn owner(conn: &Db, key: &str, claim: &Claim) -> Result<(String, bool), Error> {
        if claim.own().is_some() {
            return Err(Error::Refused(format!("{key}: it is your own task.")));
        }
        let records = match claim.holder {
            Holder::Session(_) => Record::all(conn)?,
            Holder::Tool(_) | Holder::Terminal | Holder::Own { .. } => Vec::new(),
        };
        let running = Listed::with_mine(&records);
        let claimer = Claimer {
            key,
            claim,
            records: &records,
            running: &running,
        };
        let live = claimer.live();
        let name = claimer.name();
        let owner = match (&claim.holder, live) {
            (Holder::Terminal, _) => "Claimed from a terminal. No session is known.".into(),
            (Holder::Tool(tool), _) => format!("{tool} has it. No session is known."),
            (
                Holder::Session(_),
                Some(Live {
                    working: true,
                    since,
                }),
            ) => {
                format!("{name} has it, working since {}.", clock::local_time(since))
            }
            (
                Holder::Session(_),
                Some(Live {
                    working: false,
                    since,
                }),
            ) => {
                format!("{name} has it, idle since {}.", clock::local_time(since))
            }
            (Holder::Session(_), None) => format!("{name} has it and is not running."),
            (Holder::Own { .. }, _) => {
                return Err(Error::Refused(format!("{key}: it is your own task.")));
            }
        };
        Ok((owner, live.is_some()))
    }

    pub fn of(conn: &Db, key: &str) -> Result<Value, Error> {
        let ticket_key: TicketKey = key.parse().map_err(|_| Error::NoJiraKey(key.to_string()))?;
        let claims = claimed::Claims(conn);
        let Some(note) = claims.note(&ticket_key)? else {
            return Err(Error::Refused(format!("{key}: nobody claimed it.")));
        };
        let (owner, live) = match &note.claim {
            Some(claim) => Self::owner(conn, key, claim)?,
            None => (
                "Its claim cannot be read, so nobody knows who has it.".into(),
                false,
            ),
        };
        let all_prs = Pr::by_ticket(conn);
        let mut open: Vec<String> = Vec::new();
        for ticket in Claims::reach(conn, key) {
            if let Ok(other) = ticket.parse::<TicketKey>() {
                if other != ticket_key && claims.note(&other)?.is_some() {
                    continue;
                }
            }
            if let Some(prs) = all_prs.get(&ticket) {
                for pr in prs.iter().filter(|pr| pr.open()) {
                    open.push(format!("#{}", pr.number));
                }
            }
        }
        let mut effect = Self::effect(&open);
        if live {
            effect.push_str(" The session keeps running and is told.");
        }
        Ok(json!({
            "ok": true,
            "title": format!("Claim {key} for PR Watch?"),
            "sub": format!("{owner}\n{effect}"),
        }))
    }

    fn effect(open: &[String]) -> String {
        match open {
            [] => "PR Watch plans it again.".into(),
            [one] => format!("PR Watch looks after {one} again, and may rebase and push it."),
            [most @ .., last] => format!(
                "PR Watch looks after {} and {last} again, and may rebase and push them.",
                most.join(", ")
            ),
        }
    }
}

#[cfg(test)]
#[path = "tests/claimask.rs"]
mod tests;
