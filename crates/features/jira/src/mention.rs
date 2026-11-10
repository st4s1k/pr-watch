//! A comment's "@Name" as a real mention, so Jira notifies the person. It works on the finished document, after
//! `adf::to_adf`: a description keeps "@Name" as text. A name is an "@" with no letter or digit before it and one
//! after it, in a text part outside code and links. The person is the one whose Jira name is exactly the text after
//! the "@", the longest such name. Nobody, or two people, sends nothing.
use prw_core::jira::Jira;
use prw_core::wire::{refused, Failure};
use serde_json::{json, Value};

use crate::failure;

/// The byte place of the first "@" in `text`, at `from` or after, that starts a name.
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

/// A text part that may hold a name: not inline code, not a link's label.
fn is_prose(part: &Value) -> bool {
    let marked = |kind: &str| {
        part["marks"]
            .as_array()
            .is_some_and(|marks| marks.iter().any(|mark| mark["type"] == kind))
    };
    part["type"] == "text" && !marked("code") && !marked("link")
}

fn has_name(part: &Value) -> bool {
    is_prose(part)
        && part["text"]
            .as_str()
            .is_some_and(|text| name_at(text, 0).is_some())
}

/// `part` with other words: its marks stay.
fn worded(part: &Value, text: &str) -> Value {
    let mut copy = part.clone();
    copy["text"] = json!(text);
    copy
}

/// Whether `name` is the whole name at the start of `after`: the next character ends it.
fn fits(after: &str, name: &str) -> bool {
    !name.is_empty()
        && after
            .strip_prefix(name)
            .is_some_and(|rest| !rest.starts_with(char::is_alphanumeric))
}

pub(crate) struct Mentions<'a> {
    jira: &'a Jira,
}

impl<'a> Mentions<'a> {
    pub fn of(jira: &'a Jira) -> Self {
        Mentions { jira }
    }

    /// Whether the document names anyone. No Jira call.
    pub fn asked(node: &Value) -> bool {
        node["type"] != "codeBlock"
            && node["content"]
                .as_array()
                .is_some_and(|parts| parts.iter().any(|part| has_name(part) || Self::asked(part)))
    }

    /// Every name in the document becomes a mention part, or the first wrong name is the failure.
    pub fn fill(&self, node: &mut Value) -> Result<(), Failure> {
        if node["type"] == "codeBlock" {
            return Ok(());
        }
        let Some(parts) = node.get_mut("content").and_then(Value::as_array_mut) else {
            return Ok(());
        };
        let mut filled = Vec::with_capacity(parts.len());
        for mut part in std::mem::take(parts) {
            if has_name(&part) {
                filled.extend(self.split(&part)?);
            } else {
                self.fill(&mut part)?;
                filled.push(part);
            }
        }
        *parts = filled;
        Ok(())
    }

    /// A text part as its text and mention parts, in order.
    fn split(&self, part: &Value) -> Result<Vec<Value>, Failure> {
        let text = part["text"].as_str().unwrap_or_default();
        let mut out = Vec::new();
        let mut done = 0;
        while let Some(at) = name_at(text, done) {
            let after = &text[at + 1..];
            let person = self.person(after)?;
            let name = person["displayName"].as_str().unwrap_or_default();
            if at > done {
                out.push(worded(part, &text[done..at]));
            }
            out.push(json!({"type": "mention",
                "attrs": {"id": person["accountId"], "text": format!("@{name}")}}));
            done = at + 1 + name.len();
        }
        if done < text.len() {
            out.push(worded(part, &text[done..]));
        }
        Ok(out)
    }

    /// The one active person whose Jira name starts `after`, asked by its first word.
    fn person(&self, after: &str) -> Result<Value, Failure> {
        let word: String = after.chars().take_while(|c| c.is_alphanumeric()).collect();
        let found = self
            .jira
            .get(&format!("/rest/api/3/user/search?query={word}"))
            .map_err(failure)?;
        let people: Vec<&Value> = found
            .as_array()
            .into_iter()
            .flatten()
            .filter(|one| one["active"] != false)
            .collect();
        let name_of = |one: &Value| one["displayName"].as_str().unwrap_or_default().to_string();
        let longest = people
            .iter()
            .map(|one| name_of(one))
            .filter(|name| fits(after, name))
            .max_by_key(String::len);
        let Some(name) = longest else {
            let names: Vec<String> = people.iter().map(|one| name_of(one)).collect();
            let nearest = if names.is_empty() {
                String::new()
            } else {
                format!(" Nearest: {}", names.join(", "))
            };
            return Err(refused(format!(
                "No mention sent: '@{word}' is nobody in Jira.{nearest}"
            )));
        };
        let same: Vec<&Value> = people
            .into_iter()
            .filter(|one| name_of(one) == name)
            .collect();
        match same.as_slice() {
            [one] => Ok((*one).clone()),
            _ => {
                let ids: Vec<&str> = same
                    .iter()
                    .map(|one| one["accountId"].as_str().unwrap_or_default())
                    .collect();
                Err(refused(format!(
                    "No mention sent: Jira has {} people named '{name}': {}",
                    ids.len(),
                    ids.join(", ")
                )))
            }
        }
    }
}
