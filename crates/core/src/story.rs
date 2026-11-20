//! A story and its decisions. A subtask's story is its parent in the kept read of your tickets; a ticket with no
//! parent is its own story. A decision is an agreement with the link to where it was decided. The newest one wins:
//! a decision that a later one settles no longer stands.
use std::collections::HashSet;

use serde_json::{json, Value};

use crate::store::Connection;
use crate::wire;
use crate::{claimed, clock, keep};

/// The note a story's decisions are kept as (key: the story).
const DECISIONS: &str = "ticket-decisions";

/// One story, by its key.
pub struct Story {
    pub key: String,
}

/// A decision to keep. `question`: the `<KEY>/<id>` it answers; `settles`: the decision it replaces.
pub struct Decision<'a> {
    pub text: &'a str,
    pub link: &'a str,
    pub question: Option<&'a str>,
    pub settles: Option<&'a str>,
}

impl Story {
    /// The story the decisions of `ticket` belong to: its parent, else the ticket itself.
    pub fn of(conn: &Connection, ticket: &str) -> Self {
        Story {
            key: claimed::Claims(conn)
                .story_of(ticket)
                .unwrap_or_else(|| ticket.to_string()),
        }
    }

    /// The story whose key is `key`.
    pub fn named(key: &str) -> Self {
        Story { key: key.into() }
    }

    /// Its decisions, oldest first.
    pub fn decisions(&self, conn: &Connection) -> Vec<Value> {
        keep::Keep::on(conn)
            .note_get(DECISIONS, &self.key)
            .ok()
            .flatten()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    /// Its decisions that no later one settles, oldest first.
    pub fn standing(&self, conn: &Connection) -> Vec<Value> {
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

    /// The first line of a text, cut at its first sentence and at `words` words, its end stop gone.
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

    /// One line per standing decision (its id, day, link when it has one and first words), each followed by its whole
    /// text indented by two spaces. Empty without a decision.
    pub fn lines(&self, conn: &Connection) -> Vec<String> {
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

    /// Keep one more decision, made at `now`.
    pub fn decide(
        &self,
        conn: &mut Connection,
        said: &Decision,
        now: i64,
    ) -> Result<(), wire::Failure> {
        let mut all = self.decisions(conn);
        let id = format!("d{}", all.len() + 1);
        let mut one = json!({"id": id, "text": said.text, "link": said.link, "at": clock::stamp(now),
            "question": said.question});
        if let Some(old) = said.settles {
            one["settles"] = json!(old);
        }
        all.push(one);
        keep::Keep::on(conn).note_put(DECISIONS, &self.key, &Value::Array(all).to_string())
    }
}
