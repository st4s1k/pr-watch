use serde_json::Value;

use super::known::Known;
use super::part::Part;

pub struct Swap<'a> {
    pub known: &'a Known,
    pub part: &'a Part,
}

fn whole(text: &str, word: &str) -> Vec<usize> {
    text.match_indices(word)
        .map(|(at, _)| at)
        .filter(|at| {
            let before = text[..*at].chars().next_back();
            let after = text[at + word.len()..].chars().next();
            !before.is_some_and(char::is_alphanumeric) && !after.is_some_and(char::is_alphanumeric)
        })
        .collect()
}

fn present<'a>(text: &str, words: &'a [String]) -> Vec<&'a str> {
    let mut sorted: Vec<&String> = words.iter().filter(|word| !word.is_empty()).collect();
    sorted.sort_by_key(|word| std::cmp::Reverse(word.len()));
    let mut taken: Vec<(usize, usize)> = Vec::new();
    let mut found: Vec<&str> = Vec::new();
    for word in sorted {
        for at in whole(text, word) {
            let span = (at, at + word.len());
            if taken
                .iter()
                .any(|(from, to)| span.0 < *to && *from < span.1)
            {
                continue;
            }
            taken.push(span);
            let word = word.as_str();
            if !found.contains(&word) {
                found.push(word);
            }
        }
    }
    found
}

fn replace(node: &mut Value, from: &str, to: &str) {
    if node["type"] == "text" {
        if let Some(text) = node["text"].as_str() {
            let at = whole(text, from);
            if !at.is_empty() {
                let mut out = String::new();
                let mut last = 0;
                for start in at {
                    out.push_str(&text[last..start]);
                    out.push_str(to);
                    last = start + from.len();
                }
                out.push_str(&text[last..]);
                node["text"] = Value::String(out);
            }
        }
    }
    for child in node
        .get_mut("content")
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
    {
        replace(child, from, to);
    }
}

impl Swap<'_> {
    pub fn apply(&self, node: &mut Value, text: &str) {
        let statuses = present(text, &self.known.statuses);
        if let [one] = statuses.as_slice() {
            if *one != self.part.status && !self.part.status.is_empty() {
                replace(node, one, &self.part.status);
            }
        }
        let mut everyone = self.known.people.clone();
        everyone.push("nobody".into());
        let people = present(text, &everyone);
        let owner = if self.part.assignee.is_empty() {
            "nobody"
        } else {
            self.part.assignee.as_str()
        };
        if let [one] = people.as_slice() {
            if *one != owner {
                replace(node, one, owner);
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/swap.rs"]
mod tests;
