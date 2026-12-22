use std::collections::HashSet;

use serde_json::{json, Value};

use crate::store::Db;
use crate::{claimed, keep};
use prw_types::clock;
use prw_types::ticketkey::TicketKey;

const DECISIONS: &str = "ticket-decisions";

pub struct Story {
    pub key: TicketKey,
}

pub struct Decision<'a> {
    pub text: &'a str,
    pub link: &'a str,
    pub question: Option<&'a str>,
    pub settles: Option<&'a str>,
}

impl Story {
    pub fn of(conn: &Db, ticket: &TicketKey) -> Self {
        Story {
            key: claimed::Claims(conn)
                .story_of(ticket)
                .unwrap_or_else(|| ticket.clone()),
        }
    }

    pub fn named(key: TicketKey) -> Self {
        Story { key }
    }

    pub fn decisions(&self, conn: &Db) -> Vec<Value> {
        keep::Keep::on(conn)
            .note_get(DECISIONS, self.key.as_str())
            .ok()
            .flatten()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub fn standing(&self, conn: &Db) -> Vec<Value> {
        let found = self.decisions(conn);
        let settled: HashSet<String> = found
            .iter()
            .filter_map(|one| one["settles"].as_str().map(String::from))
            .collect();
        found
            .into_iter()
            .filter(|one| !one["id"].as_str().is_some_and(|id| settled.contains(id)))
            .collect()
    }

    pub fn first(text: &str, words: usize) -> String {
        let line = text
            .lines()
            .map(str::trim)
            .find(|line| !line.is_empty())
            .unwrap_or("");
        let end = line
            .char_indices()
            .zip(line.chars().skip(1))
            .find(|((_, one), next)| ".!?".contains(*one) && next.is_whitespace())
            .map_or(line.len(), |((at, one), _)| at + one.len_utf8());
        let cut: Vec<&str> = line[..end].split_whitespace().take(words).collect();
        cut.join(" ").trim_end_matches(['.', '!', '?']).to_string()
    }

    pub fn lines(&self, conn: &Db) -> Vec<String> {
        let mut said = Vec::new();
        for one in &self.standing(conn) {
            let text = one["text"].as_str().unwrap_or("");
            let at = one["at"].as_str().unwrap_or("");
            let link = one["link"].as_str().unwrap_or("");
            let linked = if link.is_empty() {
                String::new()
            } else {
                format!(" ({link})")
            };
            said.push(format!(
                "decision {} of {}{linked}: {}.",
                one["id"].as_str().unwrap_or(""),
                &at[..at.len().min(10)],
                Self::first(text, 20),
            ));
            said.extend(text.lines().map(|line| format!("  {line}")));
        }
        said
    }

    pub fn decide(
        &self,
        conn: &mut Db,
        said: &Decision,
        now: i64,
    ) -> Result<(), prw_types::failure::Failure> {
        conn.write(|tx| {
            let mut all: Vec<Value> = keep::Keep::on(tx)
                .note_get(DECISIONS, self.key.as_str())?
                .and_then(|text| serde_json::from_str(&text).ok())
                .unwrap_or_default();
            let id = format!("d{}", all.len() + 1);
            let mut one = json!({"id": id, "text": said.text, "link": said.link, "at": clock::stamp(now),
                "question": said.question});
            if let Some(old) = said.settles {
                one["settles"] = json!(old);
            }
            all.push(one);
            keep::put_note(tx, DECISIONS, self.key.as_str(), &Value::Array(all).to_string())
        })
    }
}

#[cfg(test)]
#[path = "tests/story.rs"]
mod tests;
