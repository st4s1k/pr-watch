#[cfg(any(test, feature = "mocks"))]
use std::cell::Cell;
use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use serde_json::{Map, Number, Value};

use crate::dbkey::DbKey;
use crate::keep::Keep;
use crate::store::{AsRx, Db};
use prw_types::claim::Claim;
use prw_types::failure::{refused, Failure};
use prw_types::ticketkey::TicketKey;

pub const NOTE: &str = "ticket-claim";
pub const READ: &str = "tickets-read";
pub const READ_VERSION: &str = "tickets-read-version";
pub const READ_HEAD: &str = "tickets-read-head";

const BODY: [&str; 2] = ["rows", "family"];

const MAX_CACHED_DBS: usize = 32;

struct KeptRead {
    version: String,
    value: Arc<Value>,
    stories: Arc<Stories>,
}

impl KeptRead {
    fn cache() -> MutexGuard<'static, HashMap<DbKey, KeptRead>> {
        KEPT_READS
            .get_or_init(|| Mutex::new(HashMap::new()))
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn store_in(self, cache: &mut HashMap<DbKey, KeptRead>, key: DbKey) {
        if cache.len() >= MAX_CACHED_DBS && !cache.contains_key(&key) {
            cache.clear();
        }
        cache.insert(key, self);
    }

    fn is_only_shared_with(&self, read: &Arc<Value>) -> bool {
        const CACHE_AND_CALLER: usize = 2;
        Arc::ptr_eq(&self.value, read) && Arc::strong_count(read) == CACHE_AND_CALLER
    }

    fn renew(&mut self, head: &ReadHead, version: &str) -> bool {
        let Some(read) = Arc::get_mut(&mut self.value) else {
            return false;
        };
        head.clone().put_on(read);
        self.version = version.to_string();
        true
    }
}

#[derive(Clone)]
pub struct ReadHead(Map<String, Value>);

impl ReadHead {
    pub fn of(read: &Value) -> Self {
        let fields = read.as_object().into_iter().flatten();
        Self(
            fields
                .filter(|(name, _)| !Self::in_body(name))
                .map(|(name, value)| (name.clone(), value.clone()))
                .collect(),
        )
    }

    fn parse(text: &str) -> Option<Self> {
        match serde_json::from_str(text).ok()? {
            Value::Object(fields) => Some(Self(fields)),
            _ => None,
        }
    }

    fn text(&self) -> String {
        serde_json::to_string(&self.0).unwrap_or_default()
    }

    fn survives_its_text(&self) -> bool {
        self.0.values().all(survives_its_text)
    }

    fn in_body(name: &str) -> bool {
        BODY.contains(&name)
    }

    pub fn over(self, mut read: Value) -> Value {
        self.put_on(&mut read);
        read
    }

    fn put_on(self, read: &mut Value) {
        if let Value::Object(fields) = read {
            fields.retain(|name, _| Self::in_body(name));
            fields.extend(self.0);
        }
    }
}

fn same_body(one: &Value, other: &Value) -> bool {
    BODY.iter().all(|name| one.get(name) == other.get(name))
}

static KEPT_READS: OnceLock<Mutex<HashMap<DbKey, KeptRead>>> = OnceLock::new();

#[cfg(any(test, feature = "mocks"))]
thread_local! {
    static READ_PARSES: Cell<usize> = const { Cell::new(0) };
    static STORY_MAPS: Cell<usize> = const { Cell::new(0) };
}

#[cfg(any(test, feature = "mocks"))]
pub fn reset_read_parses() {
    READ_PARSES.set(0);
}

#[cfg(any(test, feature = "mocks"))]
pub fn reset_story_maps() {
    STORY_MAPS.set(0);
}

#[cfg(any(test, feature = "mocks"))]
pub fn story_maps() -> usize {
    STORY_MAPS.get()
}

#[cfg(any(test, feature = "mocks"))]
pub fn read_parses() -> usize {
    READ_PARSES.get()
}

#[cfg(test)]
fn forget_kept_reads() {
    KeptRead::cache().clear();
}

fn parse_read(text: &str) -> Option<Value> {
    #[cfg(any(test, feature = "mocks"))]
    READ_PARSES.set(READ_PARSES.get() + 1);
    serde_json::from_str(text).ok()
}

fn stored_read(keep: &Keep<'_, impl AsRx>) -> Result<Option<Value>, Failure> {
    let Some(body) = keep.serve_get(READ)?.as_deref().and_then(parse_read) else {
        return Ok(None);
    };
    let head = keep.serve_get(READ_HEAD)?;
    Ok(Some(match head.as_deref().and_then(ReadHead::parse) {
        Some(head) => head.over(body),
        None => body,
    }))
}

fn survives_its_text(value: &Value) -> bool {
    match value {
        Value::Number(number) if number.is_f64() => {
            number.to_string().parse::<Number>().ok().as_ref() == Some(number)
        }
        Value::Array(items) => items.iter().all(survives_its_text),
        Value::Object(fields) => fields.values().all(survives_its_text),
        _ => true,
    }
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

type Served = (Arc<Value>, Arc<Stories>);

struct Stories(BTreeMap<String, (Option<String>, Option<String>)>);

impl Stories {
    fn of(read: &Value) -> Self {
        #[cfg(any(test, feature = "mocks"))]
        STORY_MAPS.set(STORY_MAPS.get() + 1);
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

    fn place(&self, key: &str) -> Option<(Option<TicketKey>, Option<String>)> {
        let (story, label) = self.0.get(key)?;
        Some((story.as_deref().and_then(|s| s.parse().ok()), label.clone()))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StoryPlace {
    Story(TicketKey),
    Own,
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    pub text: String,
    pub claim: Option<Claim>,
}

impl Note {
    fn of(text: String) -> Self {
        let claim = Self::parse(&text).ok();
        Self { text, claim }
    }

    fn parse(text: &str) -> Result<Claim, Failure> {
        let note = serde_json::from_str(text).map_err(refused)?;
        Ok(Claim::read(&note))
    }

    fn readable(self) -> Result<Claim, Failure> {
        self.claim.map_or_else(|| Self::parse(&self.text), Ok)
    }

    fn at(&self) -> Option<&str> {
        self.claim.as_ref().map(|claim| claim.at.as_str())
    }

    pub fn own(&self) -> bool {
        self.claim.as_ref().is_some_and(|one| one.own().is_some())
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Held {
    pub key: TicketKey,
    pub claim: Result<Claim, Failure>,
}

pub struct Claims<'a>(pub &'a Db);

impl Claims<'_> {
    pub const UNREAD_HOLDER: &'static str = "someone";

    pub fn held_in(conn: &impl AsRx, key: &TicketKey) -> Option<String> {
        let Held {
            key: claimed,
            claim,
        } = Self::holder_in(conn, key)?;
        Some(match claim {
            Ok(claim) => format!(
                "{claimed} is claimed by {} since {}: PR Watch's session stops here",
                claim.name(),
                claim.at
            ),
            Err(why) => format!(
                "{claimed}'s claim could not be read ({why}): PR Watch's session stops here"
            ),
        })
    }

    fn holder_in(conn: &impl AsRx, key: &TicketKey) -> Option<Held> {
        [Some(key.clone()), Self::story_of_in(conn, key)]
            .into_iter()
            .flatten()
            .find_map(|key| {
                let claim = Self::claim_in(conn, &key).transpose()?;
                Some(Held { key, claim })
            })
    }

    fn claim_in(conn: &impl AsRx, key: &TicketKey) -> Result<Option<Claim>, Failure> {
        Self::note_in(conn, key)?.map(Note::readable).transpose()
    }

    fn note_in(conn: &impl AsRx, key: &TicketKey) -> Result<Option<Note>, Failure> {
        let text = Keep::on(conn).note_get(NOTE, key.as_str())?;
        Ok(text.map(Note::of))
    }

    fn kept_in(conn: &impl AsRx, key: &TicketKey) -> Option<Claim> {
        Self::claim_in(conn, key).ok().flatten()
    }

    fn story_of_in(conn: &impl AsRx, key: &TicketKey) -> Option<TicketKey> {
        Self::place_in(conn, key)?.0
    }

    fn place_in(conn: &impl AsRx, key: &TicketKey) -> Option<(Option<TicketKey>, Option<String>)> {
        Self::kept_read(conn).ok().flatten()?.1.place(key.as_str())
    }

    pub fn keep_read(&self, read: Arc<Value>) -> Result<(), Failure> {
        let version = next_version();
        let head = ReadHead::of(&read);
        let key = self.0.as_rx().cache_key();
        let cached = KeptRead::cache().get(&key).map(|kept| {
            (
                kept.version.clone(),
                Arc::clone(&kept.value),
                Arc::clone(&kept.stories),
            )
        });
        let unchanged = cached
            .filter(|(_, value, _)| same_body(value, &read))
            .map(|(kept_version, _, stories)| (kept_version, stories));
        let kept_version = unchanged.as_ref().map(|(kept_version, _)| &**kept_version);
        let same_body = self.write_read(&version, &head, kept_version, Some(&read))?;
        let kept_stories = unchanged.map(|(_, stories)| stories).filter(|_| same_body);
        let stories = match kept_stories {
            Some(stories) if head.survives_its_text() => stories,
            None if survives_its_text(&read) => Arc::new(Stories::of(&read)),
            _ => return Ok(()),
        };
        KeptRead {
            version,
            value: read,
            stories,
        }
        .store_in(&mut KeptRead::cache(), key);
        Ok(())
    }

    pub fn keep_same(
        &self,
        mut kept: Arc<Value>,
        head: ReadHead,
    ) -> (Arc<Value>, Result<(), Failure>) {
        let key = self.0.as_rx().cache_key();
        let kept_version = KeptRead::cache()
            .get(&key)
            .filter(|entry| entry.is_only_shared_with(&kept) && head.survives_its_text())
            .map(|entry| entry.version.clone());
        if kept_version.is_some() {
            let version = next_version();
            match self.write_read(&version, &head, kept_version.as_deref(), None) {
                Ok(true) => {
                    let mut cache = KeptRead::cache();
                    let entry = cache.get_mut(&key);
                    if let Some(entry) = entry.filter(|entry| Arc::ptr_eq(&entry.value, &kept)) {
                        drop(kept);
                        let renewed = entry.renew(&head, &version);
                        kept = Arc::clone(&entry.value);
                        if renewed {
                            return (kept, Ok(()));
                        }
                    }
                }
                Ok(false) => {}
                Err(why) => return (Arc::new(head.over((*kept).clone())), Err(why)),
            }
        }
        let read = Arc::new(head.over((*kept).clone()));
        let done = self.keep_read(Arc::clone(&read));
        (read, done)
    }

    fn write_read(
        &self,
        version: &str,
        head: &ReadHead,
        kept_version: Option<&str>,
        body: Option<&Value>,
    ) -> Result<bool, Failure> {
        let mut db = self.0;
        Db::write_step_in(
            &mut db,
            |db| *db,
            |db| {
                let keep = Keep::on(*db);
                let stored = keep.serve_get(READ_VERSION)?;
                let same_body = kept_version.is_some() && stored.as_deref() == kept_version;
                let text = head.text();
                let head = (READ_HEAD, text.as_str());
                let version = (READ_VERSION, version);
                match body {
                    _ if same_body => keep.serve_put_all(&[head, version])?,
                    Some(read) => {
                        keep.serve_put_all(&[(READ, &read.to_string()), head, version])?;
                    }
                    None => {}
                }
                Ok(same_body)
            },
        )
    }

    pub fn read(&self) -> Option<Arc<Value>> {
        self.read_checked().ok().flatten()
    }

    pub fn read_checked(&self) -> Result<Option<Arc<Value>>, Failure> {
        Ok(Self::kept_read(self.0)?.map(|(value, _)| value))
    }

    fn kept_read(conn: &impl AsRx) -> Result<Option<Served>, Failure> {
        let keep = Keep::on(conn);
        let Some(version) = keep.serve_get(READ_VERSION)? else {
            return Ok(stored_read(&keep)?.map(|value| {
                let stories = Stories::of(&value);
                (Arc::new(value), Arc::new(stories))
            }));
        };
        let key = conn.as_rx().cache_key();
        let mut cache = KeptRead::cache();
        if let Some(kept) = cache.get(&key) {
            if kept.version == version {
                return Ok(Some((Arc::clone(&kept.value), Arc::clone(&kept.stories))));
            }
        }
        let Some(value) = stored_read(&keep)?.map(Arc::new) else {
            return Ok(None);
        };
        let stories = Arc::new(Stories::of(&value));
        KeptRead {
            version,
            value: Arc::clone(&value),
            stories: Arc::clone(&stories),
        }
        .store_in(&mut cache, key);
        Ok(Some((value, stories)))
    }

    pub fn note(&self, key: &TicketKey) -> Result<Option<Note>, Failure> {
        Self::note_in(self.0, key)
    }

    pub fn kept(&self, key: &TicketKey) -> Option<Claim> {
        Self::kept_in(self.0, key)
    }

    pub fn all(&self) -> Result<Vec<(TicketKey, Note)>, Failure> {
        let mut found: Vec<(TicketKey, Note)> = Keep::on(self.0)
            .notes(NOTE)?
            .into_iter()
            .filter_map(|(key, text)| Some((key.parse().ok()?, Note::of(text))))
            .collect();
        found.sort_by(|(_, one), (_, other)| one.at().cmp(&other.at()));
        Ok(found)
    }

    pub fn story_of(&self, key: &TicketKey) -> Option<TicketKey> {
        Self::place_in(self.0, key)?.0
    }

    pub fn story_place(&self, key: &TicketKey) -> Result<StoryPlace, Failure> {
        let Some((read, _)) = Self::kept_read(self.0)? else {
            return Ok(StoryPlace::Own);
        };
        let Some(row) = rows(&read).find(|row| row["key"].as_str() == Some(key.as_str())) else {
            return Ok(StoryPlace::Unknown);
        };
        if row["subtask"] == true {
            return Ok(story_in(row)
                .and_then(|story| story.parse().ok())
                .map_or(StoryPlace::Unknown, StoryPlace::Story));
        }
        Ok(StoryPlace::Own)
    }

    pub fn stories(&self) -> Result<HashMap<String, TicketKey>, Failure> {
        let Some((_, stories)) = Self::kept_read(self.0)? else {
            return Ok(HashMap::new());
        };
        Ok(stories
            .0
            .iter()
            .filter_map(|(key, (story, _))| Some((key.clone(), story.as_deref()?.parse().ok()?)))
            .collect())
    }

    pub fn story_label(&self, key: &TicketKey) -> Option<String> {
        Self::place_in(self.0, key)?.1
    }

    pub fn holder(&self, key: &TicketKey) -> Option<Held> {
        Self::holder_in(self.0, key)
    }

    pub fn held(&self, key: &TicketKey) -> Option<String> {
        Self::held_in(self.0, key)
    }

    pub fn by(&self, key: &TicketKey) -> Option<String> {
        Some(self.holder(key)?.claim.map_or_else(
            |_| Self::UNREAD_HOLDER.to_string(),
            |claim| claim.name().to_string(),
        ))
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
