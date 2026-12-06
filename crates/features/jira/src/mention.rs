use prw_core::jira::ticket::Person;
use prw_core::ticketboard::TicketBoard;
use prw_core::wire::{refused, Failure};
use serde_json::{json, Value};

use crate::failure;
use crate::people::Match;

pub(crate) struct Mentions<'a> {
    board: &'a dyn TicketBoard,
}

impl<'a> Mentions<'a> {
    pub fn of(board: &'a dyn TicketBoard) -> Self {
        Mentions { board }
    }

    pub fn asked(node: &Value) -> bool {
        node["type"] != "codeBlock"
            && node["content"].as_array().is_some_and(|parts| {
                parts
                    .iter()
                    .any(|part| Self::has_name(part) || Self::asked(part))
            })
    }

    pub fn fill(&self, node: &mut Value) -> Result<(), Failure> {
        if node["type"] == "codeBlock" {
            return Ok(());
        }
        let Some(parts) = node.get_mut("content").and_then(Value::as_array_mut) else {
            return Ok(());
        };
        let mut filled = Vec::with_capacity(parts.len());
        for mut part in std::mem::take(parts) {
            if Self::has_name(&part) {
                filled.extend(self.split(&part)?);
            } else {
                self.fill(&mut part)?;
                filled.push(part);
            }
        }
        *parts = filled;
        Ok(())
    }

    fn split(&self, part: &Value) -> Result<Vec<Value>, Failure> {
        let text = part["text"].as_str().unwrap_or_default();
        let mut out = Vec::new();
        let mut done = 0;
        while let Some(at) = Self::name_at(text, done) {
            let after = &text[at + 1..];
            let person = self.person(after)?;
            let name = person.display_name.as_str();
            if at > done {
                out.push(Self::worded(part, &text[done..at]));
            }
            out.push(json!({"type": "mention",
                "attrs": {"id": person.account_id, "text": format!("@{name}")}}));
            done = at + 1 + name.len();
        }
        if done < text.len() {
            out.push(Self::worded(part, &text[done..]));
        }
        Ok(out)
    }

    fn person(&self, after: &str) -> Result<Person, Failure> {
        match Match::find_on(self.board, after).map_err(failure)? {
            Match::One(one) => Ok(one),
            Match::Nobody { word, names } => {
                let nearest = if names.is_empty() {
                    String::new()
                } else {
                    format!(" Nearest: {}", names.join(", "))
                };
                Err(refused(format!(
                    "No mention sent: '@{word}' is nobody in Jira.{nearest}"
                )))
            }
            Match::Several { name, ids } => Err(refused(format!(
                "No mention sent: Jira has {} people named '{name}': {}",
                ids.len(),
                ids.join(", ")
            ))),
        }
    }

    fn name_at(text: &str, from: usize) -> Option<usize> {
        let mut before = None;
        for (at, c) in text.char_indices() {
            let starts = at >= from
                && c == '@'
                && !before.is_some_and(char::is_alphanumeric)
                && text[at + 1..].starts_with(char::is_alphanumeric);
            if starts {
                return Some(at);
            }
            before = Some(c);
        }
        None
    }

    fn is_prose(part: &Value) -> bool {
        let marked = |kind: &str| {
            part["marks"]
                .as_array()
                .is_some_and(|marks| marks.iter().any(|mark| mark["type"] == kind))
        };
        part["type"] == "text" && !marked("code") && !marked("link")
    }

    fn has_name(part: &Value) -> bool {
        Self::is_prose(part)
            && part["text"]
                .as_str()
                .is_some_and(|text| Self::name_at(text, 0).is_some())
    }

    fn worded(part: &Value, text: &str) -> Value {
        let mut copy = part.clone();
        copy["text"] = json!(text);
        copy
    }
}

pub fn mentions(body: &Value, account: &str) -> bool {
    (body["type"] == "mention" && body["attrs"]["id"] == account)
        || body["content"]
            .as_array()
            .is_some_and(|parts| parts.iter().any(|part| mentions(part, account)))
}

#[cfg(test)]
#[path = "tests/mention.rs"]
mod tests;
