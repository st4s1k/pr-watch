use prw_pr::engine::PrivateHead;
use prw_store::decision::{Change, Decision};
use prw_types::TicketKey;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;

pub const CHANGED: &str = "ticket-changed";

pub struct DuePr {
    pub key: String,
    pub read: BTreeMap<String, Value>,
    pub compared: BTreeMap<TicketKey, String>,
}

impl DuePr {
    pub fn tickets(&self) -> impl Iterator<Item = TicketKey> + '_ {
        self.read.keys().filter_map(|key| key.parse().ok())
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct ComparedStamp {
    pub pr: String,
    pub ticket: TicketKey,
    pub stamp: String,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct TicketsToRead {
    pub tickets: BTreeSet<TicketKey>,
    pub stamps: Vec<ComparedStamp>,
}

pub struct TicketPrintRule;

impl TicketPrintRule {
    pub fn short_hash(value: &Value) -> String {
        let sum = Sha256::digest(value.to_string().as_bytes());
        sum.iter().take(6).fold(String::new(), |mut out, byte| {
            let _ = write!(out, "{byte:02x}");
            out
        })
    }

    pub fn changes(read: &BTreeMap<String, Value>, now: &BTreeMap<String, Value>) -> String {
        let mut said = Vec::new();
        for (key, was) in read {
            let Some(found) = now.get(key) else { continue };
            if found["text"] != was["text"] {
                said.push(format!("{key} edited"));
            } else if found["count"].as_i64() > was["count"].as_i64() {
                said.push(format!("{key} new comment"));
            } else if found["comments"] != was["comments"] {
                said.push(format!("{key} comment changed"));
            }
        }
        said.join(", ")
    }

    pub fn tickets_to_read(
        due: &[DuePr],
        updated: Option<&HashMap<String, String>>,
    ) -> TicketsToRead {
        let mut found = TicketsToRead::default();
        for pr in due {
            for ticket in pr.tickets() {
                let today = updated.and_then(|stamps| stamps.get(ticket.as_str()));
                if today.is_some() && today == pr.compared.get(&ticket) {
                    continue;
                }
                if let Some(stamp) = today {
                    found.stamps.push(ComparedStamp {
                        pr: pr.key.clone(),
                        ticket: ticket.clone(),
                        stamp: stamp.clone(),
                    });
                }
                found.tickets.insert(ticket);
            }
        }
        found
    }

    pub fn mark_decision(key: &str, said: &str, already_marked: bool) -> Decision<()> {
        if said.is_empty() || already_marked {
            return Decision::default();
        }
        let mut changes = vec![Change::NoteText {
            kind: CHANGED,
            key: key.into(),
            value: said.into(),
        }];
        changes.extend(PrivateHead::clears(key));
        Decision {
            changes,
            actions: Vec::new(),
        }
    }
}

#[cfg(test)]
#[path = "tests/ticketprint.rs"]
mod tests;
