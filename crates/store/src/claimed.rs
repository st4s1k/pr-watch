use std::borrow::Cow;
#[cfg(any(test, feature = "mocks"))]
use std::cell::Cell;
use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::keep::Keep;
use crate::store::{AsRx, Db, DbKey};
use prw_core::log::OrLog;
use prw_types::claim::Claim;
use prw_types::failure::{usage, Failure};
use prw_types::ticketkey::TicketKey;

pub const NOTE: &str = "ticket-claim";
pub const READ: &str = "tickets-read";
pub const READ_VERSION: &str = "tickets-read-version";
pub const STORIES: &str = "tickets-stories";

const MAX_CACHED_DBS: usize = 32;

struct KeptRead {
    version: String,
    value: Arc<Value>,
}

static KEPT_READS: OnceLock<Mutex<HashMap<DbKey, KeptRead>>> = OnceLock::new();

#[cfg(any(test, feature = "mocks"))]
thread_local! {
    static READ_PARSES: Cell<usize> = const { Cell::new(0) };
}

#[cfg(any(test, feature = "mocks"))]
pub fn reset_read_parses() {
    READ_PARSES.set(0);
}

#[cfg(any(test, feature = "mocks"))]
pub fn read_parses() -> usize {
    READ_PARSES.get()
}

fn parse_read(text: &str) -> Option<Value> {
    #[cfg(any(test, feature = "mocks"))]
    READ_PARSES.set(READ_PARSES.get() + 1);
    serde_json::from_str(text).ok()
}

fn next_version() -> String {
    static SEQ: AtomicU64 = AtomicU64::new(1);
    let seq = SEQ.fetch_add(1, Ordering::Relaxed);
    let mut bytes = [0u8; 8];
    let salt = if getrandom::fill(&mut bytes).is_ok() {
        u64::from_le_bytes(bytes)
    } else {
        u64::from(std::process::id())
    };
    format!("{seq:x}-{salt:016x}")
}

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

struct PlaceFound {
    place: Option<(Option<TicketKey>, Option<String>)>,
    backfill: Option<String>,
}

pub struct Claims<'a>(pub &'a Db);

impl Claims<'_> {
    pub fn held_in(conn: &impl AsRx, key: &TicketKey) -> Option<String> {
        let claimed = [Some(key.clone()), Self::story_of_in(conn, key)]
            .into_iter()
            .flatten()
            .find(|claimed| Self::kept_in(conn, claimed).is_some())?;
        let claim = Self::kept_in(conn, &claimed)?;
        Some(format!(
            "{claimed} is claimed by {} since {}: PR Watch's session stops here",
            claim.name(),
            claim.at
        ))
    }

    fn kept_in(conn: &impl AsRx, key: &TicketKey) -> Option<Claim> {
        let note =
            serde_json::from_str(&Keep::on(conn).note_get(NOTE, key.as_str()).ok().flatten()?);
        note.ok().map(|note| Claim::read(&note))
    }

    fn story_of_in(conn: &impl AsRx, key: &TicketKey) -> Option<TicketKey> {
        Self::place_in(conn, key).place?.0
    }

    fn place_in(conn: &impl AsRx, key: &TicketKey) -> PlaceFound {
        if let Some(Ok(places)) = Keep::on(conn)
            .serve_get(STORIES)
            .ok()
            .flatten()
            .as_deref()
            .map(serde_json::from_str::<Vec<Place>>)
        {
            let found = places
                .into_iter()
                .find(|place| place.0.as_str() == key.as_str())
                .map(|place| {
                    (
                        place.1.and_then(|s| s.as_str().parse().ok()),
                        place.2.map(Text::into_owned),
                    )
                });
            return PlaceFound {
                place: found,
                backfill: None,
            };
        }
        let Some(read) = Keep::on(conn)
            .serve_get(READ)
            .ok()
            .flatten()
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        else {
            return PlaceFound {
                place: None,
                backfill: None,
            };
        };
        let stories = Stories::of(&read);
        let backfill = stories.encode().ok();
        let place = stories
            .remove(key.as_str())
            .map(|(story, label)| (story.and_then(|s| s.parse().ok()), label));
        PlaceFound { place, backfill }
    }

    pub fn keep_read(&self, read: &Value) -> Result<(), Failure> {
        let index = Stories::of(read).encode()?;
        let text = read.to_string();
        let version = next_version();
        Keep::on(self.0).serve_put_all(&[
            (STORIES, &index),
            (READ, &text),
            (READ_VERSION, &version),
        ])
    }

    pub fn read(&self) -> Option<Arc<Value>> {
        let Some(version) = Keep::on(self.0).serve_get(READ_VERSION).ok().flatten() else {
            let text = Keep::on(self.0).serve_get(READ).ok().flatten()?;
            return parse_read(&text).map(Arc::new);
        };
        let key = self.0.cache_key();
        let cache = KEPT_READS.get_or_init(|| Mutex::new(HashMap::new()));
        let mut guard = cache
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(kept) = guard.get(&key) {
            if kept.version == version {
                return Some(Arc::clone(&kept.value));
            }
        }
        let text = Keep::on(self.0).serve_get(READ).ok().flatten()?;
        let value = Arc::new(parse_read(&text)?);
        if guard.len() >= MAX_CACHED_DBS && !guard.contains_key(&key) {
            guard.clear();
        }
        guard.insert(
            key,
            KeptRead {
                version,
                value: Arc::clone(&value),
            },
        );
        Some(value)
    }

    fn place_of(&self, key: &TicketKey) -> Option<(Option<TicketKey>, Option<String>)> {
        let found = Self::place_in(self.0, key);
        if let Some(index) = found.backfill {
            Keep::on(self.0)
                .serve_put(STORIES, &index)
                .or_log("stories index");
        }
        found.place
    }

    pub fn kept(&self, key: &TicketKey) -> Option<Claim> {
        Self::kept_in(self.0, key)
    }

    pub fn all(&self) -> Result<Vec<(TicketKey, Claim)>, Failure> {
        let mut found: Vec<(TicketKey, Claim)> = Keep::on(self.0)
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

    pub fn stories(&self) -> HashMap<String, TicketKey> {
        let kept = Keep::on(self.0).serve_get(STORIES).ok().flatten();
        let places: Vec<(String, Option<String>)> =
            match kept.as_deref().map(serde_json::from_str::<Vec<Place>>) {
                Some(Ok(places)) => places
                    .into_iter()
                    .map(|place| (place.0.into_owned(), place.1.map(Text::into_owned)))
                    .collect(),
                Some(Err(_)) | None => self
                    .read()
                    .map(|read| {
                        Stories::of(&read)
                            .0
                            .into_iter()
                            .map(|(key, (story, _))| (key, story))
                            .collect()
                    })
                    .unwrap_or_default(),
            };
        places
            .into_iter()
            .filter_map(|(key, story)| Some((key, story?.parse().ok()?)))
            .collect()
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
