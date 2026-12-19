use prw_pr::engine::PRIVATE;
use prw_store::decision::{Change, Decision};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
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
            ],
            actions: Vec::new(),
        }
    }
}

#[cfg(test)]
#[path = "tests/ticketprint.rs"]
mod tests;
