use prw_pr::engine::{PRIVATE, PRIVATE_ON};
use prw_store::decision::{Change, Decision};
use prw_types::TicketKey;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;

pub const CHANGED: &str = "ticket-changed";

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

    pub fn keys_to_read(
        keys: &[TicketKey],
        updated: Option<&HashMap<String, String>>,
        kept: &HashMap<String, String>,
    ) -> (Vec<TicketKey>, Vec<(TicketKey, String)>) {
        let Some(updated_map) = updated else {
            return (keys.to_vec(), Vec::new());
        };
        let mut to_read = Vec::new();
        let mut to_record = Vec::new();
        for key in keys {
            match updated_map.get(key.as_str()) {
                Some(current) => {
                    if kept.get(key.as_str()).map(String::as_str) != Some(current.as_str()) {
                        to_read.push(key.clone());
                        to_record.push((key.clone(), current.clone()));
                    }
                }
                None => to_read.push(key.clone()),
            }
        }
        (to_read, to_record)
    }

    pub fn mark_decision(key: &str, said: &str, already_marked: bool) -> Decision<()> {
        if said.is_empty() || already_marked {
            return Decision::default();
        }
        Decision {
            changes: vec![
                Change::NoteText {
                    kind: CHANGED,
                    key: key.into(),
                    value: said.into(),
                },
                Change::Clear {
                    kind: PRIVATE,
                    key: key.into(),
                },
                Change::Clear {
                    kind: PRIVATE_ON,
                    key: key.into(),
                },
            ],
            actions: Vec::new(),
        }
    }
}

#[cfg(test)]
#[path = "tests/ticketprint.rs"]
mod tests;
