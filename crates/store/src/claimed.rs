use std::borrow::Cow;
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::keep;
use crate::store::Connection;
use prw_types::claim::Claim;
use prw_types::failure::{usage, Failure};
use prw_types::ticketkey::TicketKey;

pub const NOTE: &str = "ticket-claim";
pub const READ: &str = "tickets-read";
pub const STORIES: &str = "tickets-stories";

pub fn rows(read: &Value) -> impl Iterator<Item = &Value> {
    ["rows", "family"]
        .iter()
        .flat_map(|name| read[name].as_array().into_iter().flatten())
}

pub fn projects(read: &Value) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for row in read["rows"].as_array().into_iter().flatten() {
        if let Some((project, _)) = row["key"].as_str().and_then(|key| key.rsplit_once('-')) {
            if !found.iter().any(|one| one == project) {
                found.push(project.to_string());
            }
        }
    }
    found
}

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

#[derive(Serialize, Deserialize)]
struct Place<'a>(
    #[serde(borrow)] Text<'a>,
    #[serde(borrow)] Option<Text<'a>>,
    #[serde(borrow)] Option<Text<'a>>,
);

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

pub struct Claims<'a>(pub &'a Connection);

impl Claims<'_> {
    pub fn keep_read(&self, read: &Value) -> Result<(), Failure> {
        let index = Stories::of(read).encode()?;
        keep::Keep::on(self.0).serve_put_all(&[(STORIES, &index), (READ, &read.to_string())])
    }

    pub fn read(&self) -> Option<Value> {
        serde_json::from_str(&keep::Keep::on(self.0).serve_get(READ).ok().flatten()?).ok()
    }

    fn place_of(&self, key: &TicketKey) -> Option<(Option<TicketKey>, Option<String>)> {
        let kept = keep::Keep::on(self.0).serve_get(STORIES).ok().flatten();
        if let Some(Ok(places)) = kept.as_deref().map(serde_json::from_str::<Vec<Place>>) {
            return places
                .into_iter()
                .find(|place| place.0.as_str() == key.as_str())
                .map(|place| {
                    (
                        place.1.and_then(|s| s.as_str().parse().ok()),
                        place.2.map(Text::into_owned),
                    )
                });
        }
        let stories = Stories::of(&self.read()?);
        if let Ok(index) = stories.encode() {
            let _ = keep::Keep::on(self.0).serve_put(STORIES, &index);
        }
        stories
            .remove(key.as_str())
            .map(|(story, label)| (story.and_then(|s| s.parse().ok()), label))
    }

    pub fn kept(&self, key: &TicketKey) -> Option<Claim> {
        let note = serde_json::from_str(
            &keep::Keep::on(self.0)
                .note_get(NOTE, key.as_str())
                .ok()
                .flatten()?,
        );
        note.ok().map(|note| Claim::read(&note))
    }

    pub fn all(&self) -> Result<Vec<(TicketKey, Claim)>, Failure> {
        let mut found: Vec<(TicketKey, Claim)> = keep::Keep::on(self.0)
            .notes(NOTE)?
            .into_iter()
            .filter_map(|(key, text)| {
                Some((
                    key.parse().ok()?,
                    Claim::read(&serde_json::from_str(&text).ok()?),
                ))
            })
            .collect();
        found.sort_by(|one, other| one.1.at.cmp(&other.1.at));
        Ok(found)
    }

    pub fn story_of(&self, key: &TicketKey) -> Option<TicketKey> {
        self.place_of(key)?.0
    }

    pub fn story_label(&self, key: &TicketKey) -> Option<String> {
        self.place_of(key)?.1
    }

    pub fn holder(&self, key: &TicketKey) -> Option<TicketKey> {
        [Some(key.clone()), self.story_of(key)]
            .into_iter()
            .flatten()
            .find(|claimed| self.kept(claimed).is_some())
    }

    pub fn held(&self, key: &TicketKey) -> Option<String> {
        let claimed = self.holder(key)?;
        let claim = self.kept(&claimed)?;
        Some(format!(
            "{claimed} is claimed by {} since {}: PR Watch's session stops here",
            claim.name(),
            claim.at
        ))
    }

    pub fn by(&self, key: &TicketKey) -> Option<String> {
        Some(self.kept(&self.holder(key)?)?.name().to_string())
    }

    pub fn children(&self, story: &str) -> Vec<String> {
        let Some(data) = self.read() else {
            return Vec::new();
        };
        rows(&data)
            .filter(|row| row["parent"]["key"] == story)
            .filter_map(|row| row["key"].as_str().map(String::from))
            .collect()
    }
}

#[cfg(test)]
#[path = "tests/claimed.rs"]
mod tests;
