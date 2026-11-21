//! Your claims on tickets, read by every job that would start on a ticket's PRs: a claim (`ticket-claim`, {by, at}) says
//! you are on the ticket, so PR Watch keeps off it. Writing the claim is the ticket flow's (`prw claim-ticket`).
use std::borrow::Cow;
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::keep;
use crate::store::Connection;
use crate::wire::{usage, Failure};

/// The note a claim is kept as (key: the ticket).
pub const NOTE: &str = "ticket-claim";
/// The kept read of your tickets, where a subtask names its story.
pub const READ: &str = "tickets-read";
/// The read's small story index, kept beside it by `Claims::keep_read`.
pub const STORIES: &str = "tickets-stories";

/// Every row of a read, yours then the family's.
pub fn rows(read: &Value) -> impl Iterator<Item = &Value> {
    ["rows", "family"]
        .iter()
        .flat_map(|name| read[name].as_array().into_iter().flatten())
}

/// The story a ticket belongs to: its parent, only when the ticket is a real subtask. A Task under an epic is a lone
/// ticket, as in the old app's `search.story`.
pub fn story_in(row: &Value) -> Option<&str> {
    row["parent"]["key"]
        .as_str()
        .filter(|_| row["subtask"] == true)
}

fn label_in(row: &Value) -> Option<String> {
    row["parent"]["title"]
        .as_str()
        .and_then(|title| title.split_once(':'))
        .map(|(label, _)| label.trim().to_string())
        .filter(|label| !label.is_empty() && !label.contains(' '))
}

/// A JSON string that borrows from the input when unescaped, and allocates only when an escape needs decoding.
#[derive(Serialize)]
#[serde(transparent)]
struct Text<'a>(Cow<'a, str>);

impl<'a> Text<'a> {
    fn borrowed(text: &'a str) -> Self {
        Self(Cow::Borrowed(text))
    }

    fn as_str(&self) -> &str {
        &self.0
    }

    fn into_owned(self) -> String {
        self.0.into_owned()
    }
}

impl<'de: 'a, 'a> Deserialize<'de> for Text<'a> {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Visit;
        impl<'de> serde::de::Visitor<'de> for Visit {
            type Value = Text<'de>;

            fn expecting(&self, out: &mut std::fmt::Formatter) -> std::fmt::Result {
                out.write_str("a string")
            }

            fn visit_borrowed_str<E>(self, text: &'de str) -> Result<Self::Value, E> {
                Ok(Text(Cow::Borrowed(text)))
            }

            fn visit_str<E>(self, text: &str) -> Result<Self::Value, E> {
                Ok(Text(Cow::Owned(text.to_string())))
            }

            fn visit_string<E>(self, text: String) -> Result<Self::Value, E> {
                Ok(Text(Cow::Owned(text)))
            }
        }
        deserializer.deserialize_str(Visit)
    }
}

/// One ticket of the index, kept as the array [key, story, label]: unescaped text borrows with no copy, and escaped
/// text still reads.
#[derive(Serialize, Deserialize)]
struct Place<'a>(
    #[serde(borrow)] Text<'a>,
    #[serde(borrow)] Option<Text<'a>>,
    #[serde(borrow)] Option<Text<'a>>,
);

/// The story and the title number of each ticket of a read that has one; the first row of a key wins.
struct Stories(BTreeMap<String, (Option<String>, Option<String>)>);

impl Stories {
    fn of(read: &Value) -> Self {
        let mut stories = BTreeMap::new();
        for row in rows(read) {
            if let Some(key) = row["key"].as_str() {
                stories
                    .entry(key.to_string())
                    .or_insert_with(|| (story_in(row).map(String::from), label_in(row)));
            }
        }
        stories.retain(|_, (story, label)| story.is_some() || label.is_some());
        Self(stories)
    }

    fn places(&self) -> Vec<Place<'_>> {
        self.0
            .iter()
            .map(|(key, (story, label))| {
                Place(
                    Text::borrowed(key),
                    story.as_deref().map(Text::borrowed),
                    label.as_deref().map(Text::borrowed),
                )
            })
            .collect()
    }

    fn encode(&self) -> Result<String, Failure> {
        serde_json::to_string(&self.places())
            .map_err(|err| usage(format!("tickets-stories: {err}")))
    }

    fn remove(mut self, key: &str) -> Option<(Option<String>, Option<String>)> {
        self.0.remove(key)
    }
}

/// Your claims, read from the kept notes.
pub struct Claims<'a>(pub &'a Connection);

impl Claims<'_> {
    /// Keep a read of your tickets and its small story index, in one write: the index never goes ahead of the read.
    pub fn keep_read(&self, read: &Value) -> Result<(), Failure> {
        let index = Stories::of(read).encode()?;
        keep::Keep::on(self.0).serve_put_all(&[(STORIES, &index), (READ, &read.to_string())])
    }

    /// The kept read of your tickets; none before the first.
    pub fn read(&self) -> Option<Value> {
        serde_json::from_str(&keep::Keep::on(self.0).serve_get(READ).ok().flatten()?).ok()
    }

    /// The (story, title number) of `key` from the index; when no index is kept yet (an upgraded db before its first
    /// Jira read, or Manual mode), build and keep it once from the kept read so later lookups never reparse it.
    fn place_of(&self, key: &str) -> Option<(Option<String>, Option<String>)> {
        let kept = keep::Keep::on(self.0).serve_get(STORIES).ok().flatten();
        if let Some(Ok(places)) = kept.as_deref().map(serde_json::from_str::<Vec<Place>>) {
            return places
                .into_iter()
                .find(|place| place.0.as_str() == key)
                .map(|place| (place.1.map(Text::into_owned), place.2.map(Text::into_owned)));
        }
        let stories = Stories::of(&self.read()?);
        if let Ok(index) = stories.encode() {
            let _ = keep::Keep::on(self.0).serve_put(STORIES, &index);
        }
        stories.remove(key)
    }

    /// The claim kept on `key` itself: {by, at}.
    pub fn kept(&self, key: &str) -> Option<Value> {
        serde_json::from_str(&keep::Keep::on(self.0).note_get(NOTE, key).ok().flatten()?).ok()
    }

    /// Every claim: (ticket, {by, at, ...}), oldest `at` first; a note that does not read is left out.
    pub fn all(&self) -> Result<Vec<(String, Value)>, Failure> {
        let mut found: Vec<(String, Value)> = keep::Keep::on(self.0)
            .notes(NOTE)?
            .into_iter()
            .filter_map(|(key, text)| Some((key, serde_json::from_str(&text).ok()?)))
            .collect();
        found.sort_by(|one, other| one.1["at"].as_str().cmp(&other.1["at"].as_str()));
        Ok(found)
    }

    /// The story of a real subtask in the kept read of your tickets; none for a Task under an epic.
    pub fn story_of(&self, key: &str) -> Option<String> {
        self.place_of(key)?.0
    }

    /// The title number of a subtask's story ("ORD-028" in "ORD-028: Orders Retention"): the word the ticket board puts in the
    /// name of the session it opens for the story.
    pub fn story_label(&self, key: &str) -> Option<String> {
        self.place_of(key)?.1
    }

    /// The key whose claim holds `key` (its own, else its story's); none when nobody is on it or `key` is empty.
    pub fn holder(&self, key: &str) -> Option<String> {
        if key.is_empty() {
            return None;
        }
        [Some(key.to_string()), self.story_of(key)]
            .into_iter()
            .flatten()
            .find(|claimed| self.kept(claimed).is_some())
    }

    /// The claim that holds `key` (its own, or its story's), as a line saying whose it is; none when nobody is on it or
    /// `key` is empty. No time limit.
    pub fn held(&self, key: &str) -> Option<String> {
        let claimed = self.holder(key)?;
        let claim = self.kept(&claimed)?;
        Some(format!(
            "{claimed} is claimed by {} since {}: PR Watch's session stops here",
            claim["by"].as_str().unwrap_or("a terminal"),
            claim["at"].as_str().unwrap_or("")
        ))
    }

    /// Who the claim that holds `key` (its own, or its story's) is by; none when nobody is on it or `key` is empty.
    pub fn by(&self, key: &str) -> Option<String> {
        let claim = self.kept(&self.holder(key)?)?;
        Some(claim["by"].as_str().unwrap_or("a terminal").to_string())
    }
}

#[cfg(test)]
#[path = "tests/claimed.rs"]
mod tests;
