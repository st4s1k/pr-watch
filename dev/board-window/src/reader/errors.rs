// The Errors card, made from files and git (the read in Rust, part 10): each PR Watch error record the runner's triage took
// (state/errors.json, written by src/errors/store.rs), what it decided and where that stands now, and the counts. A file
// it cannot read, a kind it does not know and a git or log read that fails are a reason in red, never a calm card.
// The follow rule was follow() and status() in devboard/hooks/reader/errors.ts. landed.rs was landed.ts (main's own commits and the dropped).
use super::holds::iso;
use super::items::dots_off;
use super::landed::{self, Open};
use super::lanes::{stamp_at, text as after_stamp};
use super::when::When;
use super::Kept;
use crate::cmds::devhome::DevHome;
use crate::Error;
use jiff::Zoned;
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::LazyLock;

/// What the triage decided for a record
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Bug,
    Already,
    Back,
    Network,
    Known,
    Gone,
    Other,
}

impl Kind {
    fn of(word: &str) -> Option<Kind> {
        Some(match word {
            "bug" => Kind::Bug,
            "already" => Kind::Already,
            "back" => Kind::Back,
            "network" => Kind::Network,
            "known" => Kind::Known,
            "gone" => Kind::Gone,
            "other" => Kind::Other,
            _ => return None,
        })
    }

    /// Whether the triage queued an item for it: followed in queue.log
    fn queued(self) -> bool {
        matches!(self, Kind::Bug | Kind::Back)
    }
}

/// What the triage said about a record ("" for what it did not say). A kind it does not give is the word, as the reason
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Outcome {
    pub kind: Result<Kind, String>,
    pub text: String,
    pub title: String,
    pub at: String,
    pub fixed_in: String,
    pub fix: String,
    pub commit: String,
}

/// Where a record stands now
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub enum Status {
    Looked,
    Again,
    Done,
    Queued,
    Building,
    Shipping,
    Pushed,
    Fixed(String),
    Unreleased,
    Parked,
    Dropped,
    Unknown,
}

impl Status {
    pub fn words(&self) -> String {
        match self {
            Status::Looked => "being looked at".into(),
            Status::Again => "again in the next batch".into(),
            Status::Done => "done".into(),
            Status::Queued => "queued".into(),
            Status::Building => "building".into(),
            Status::Shipping => "shipping".into(),
            Status::Pushed => "pushed".into(),
            Status::Fixed(tag) => format!("fixed in {tag}"),
            Status::Unreleased => "fixed, not released yet".into(),
            Status::Parked => "parked".into(),
            Status::Dropped => "dropped".into(),
            Status::Unknown => "unknown".into(),
        }
    }

    /// Whether it is over, so Clear may take it off the list
    pub fn finished(&self) -> bool {
        matches!(
            self,
            Status::Done | Status::Fixed(_) | Status::Unreleased | Status::Parked | Status::Dropped
        )
    }
}

/// One error record as the card shows it
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct ErrorRow {
    pub id: String,
    pub when: String,
    pub severity: String,
    pub source: String,
    pub message: String,
    pub link: String,
    pub lane: String,
    pub outcome: Option<Outcome>,
    pub status: Status,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Counts {
    pub handled_today: usize,
    pub in_progress: usize,
    pub done: usize,
    pub came_back: usize,
}

/// The rows newest first, their counts, whether there is no store yet, and what it could not read (one line each)
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Errors {
    pub rows: Vec<ErrorRow>,
    pub counts: Counts,
    pub none_yet: bool,
    #[serde(default)]
    pub bad: Vec<String>,
}

type Entry = Map<String, Value>;

/// "came back this week": the last 7 days
const WEEK_SECONDS: i64 = 7 * 24 * 3600;

fn re(pattern: &str) -> Regex {
    Regex::new(pattern).expect("a fixed pattern")
}

static RELEASED: LazyLock<Regex> = LazyLock::new(|| re(r"^\s+released (v\S+)"));
/// The bug runner pushed to main, or its release step did not release: what was shipping now waits for a release
static PUSHED: LazyLock<Regex> =
    LazyLock::new(|| re(r"^\s+(pushed \w+ to main|nothing to release|release v\S+ failed)"));
static PARKED: LazyLock<Regex> = LazyLock::new(|| re(r#"^\s+parked "(.+?)":"#));

/// A field's text, "" when it is missing or no text
fn text_of(e: &Entry, key: &str) -> String {
    e.get(key).and_then(Value::as_str).unwrap_or("").to_string()
}

/// The triage's word on a record: its outcome, none when it has no record of one
fn outcome_of(e: &Entry) -> Option<&Entry> {
    e.get("outcome").and_then(Value::as_object)
}

/// A title as the follow rule keys it: trimmed, closing full stops off
pub(crate) fn key(title: &str) -> String {
    dots_off(title.trim()).trim().to_string()
}

/// Each followed title and where the bug runner's lines put it
struct Followed {
    state: BTreeMap<String, Status>,
    want: BTreeMap<String, i64>, // when the first record of the title was taken, to the minute (seconds since 1970)
}

/// When the first queued record of each title was taken, to the minute (seconds since 1970)
fn want_of(entries: &[Entry]) -> BTreeMap<String, i64> {
    let mut want: BTreeMap<String, i64> = BTreeMap::new();
    for e in entries {
        let Some(taken) = e.get("taken").and_then(Value::as_str).and_then(iso) else {
            continue;
        };
        let minute = taken.as_second().div_euclid(60) * 60;
        let Some(o) = outcome_of(e) else { continue };
        let queued = Kind::of(&text_of(o, "kind")).is_some_and(Kind::queued);
        if queued && !text_of(o, "title").is_empty() {
            let at = want.entry(key(&text_of(o, "title"))).or_insert(minute);
            *at = (*at).min(minute);
        }
    }
    want
}

/// Each item a triage queued (a bug, or one that came back), where it is: queued, building, shipping, pushed, fixed in vX.Y.Z,
/// parked; only the bug runner's lines after the record was taken count (errors.ts follow(), line for line)
fn follow(entries: &[Entry], log: &[String]) -> Followed {
    let want = want_of(entries);
    let mut state: BTreeMap<String, Status> =
        want.keys().map(|t| (t.clone(), Status::Queued)).collect();
    if want.is_empty() {
        return Followed { state, want };
    }
    let fixed = |state: &mut BTreeMap<String, Status>, titles: &BTreeSet<String>, tag: &str| {
        titles.iter().for_each(|t| {
            state.insert(t.clone(), Status::Fixed(tag.to_string()));
        });
    };
    let mut cur: Option<String> = None;
    let (mut shipping, mut unreleased): (BTreeSet<String>, BTreeSet<String>) = Default::default();
    for l in log {
        let Some(at) = stamp_at(l).map(|t| t.as_second()) else {
            continue;
        };
        let line = after_stamp(l);
        let Some(text) = line.strip_prefix("[bugs] ") else {
            if let Some(c) = RELEASED.captures(line) {
                fixed(&mut state, &unreleased, &c[1]); // a release of main holds what the bug runner pushed before
                unreleased.clear();
            }
            continue;
        };
        let released = RELEASED.captures(text).map(|c| c[1].to_string());
        let now = cur.as_ref().and_then(|c| state.get(c)).cloned();
        if let Some(rest) = text.strip_prefix("start: ") {
            let title = key(rest.split(" (while").next().unwrap_or(""));
            if let Some(was) = state.get(&title) {
                if at >= want[&title] && !matches!(was, Status::Parked | Status::Fixed(_)) {
                    state.insert(title.clone(), Status::Building);
                }
            }
            cur = Some(title);
        } else if text.contains("  build session: READY ") && now == Some(Status::Building) {
            let title = cur.clone().unwrap_or_default();
            state.insert(title.clone(), Status::Shipping);
            shipping.insert(title);
        } else if (text.starts_with("stopping") || text.starts_with("no progress on"))
            && now == Some(Status::Building)
        {
            state.insert(cur.clone().unwrap_or_default(), Status::Queued); // it is built again from the list
        } else if let Some(tag) = released {
            fixed(
                &mut state,
                &shipping.union(&unreleased).cloned().collect(),
                &tag,
            );
            shipping.clear();
            unreleased.clear();
        } else if PUSHED.is_match(text) {
            shipping.iter().for_each(|t| {
                state.insert(t.clone(), Status::Pushed);
            });
            unreleased.extend(std::mem::take(&mut shipping));
        } else if let Some(c) = PARKED.captures(text) {
            let name = key(&c[1]);
            for (t, taken) in &want {
                if !name.is_empty()
                    && (name.starts_with(t.as_str()) || t.starts_with(&name))
                    && at >= *taken
                {
                    state.insert(t.clone(), Status::Parked);
                    shipping.remove(t);
                }
            }
        }
    }
    Followed { state, want }
}

/// The error records each followed title came from
fn records_of(entries: &[Entry]) -> BTreeMap<String, Vec<String>> {
    let mut ids: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for e in entries {
        let Some(o) = outcome_of(e) else { continue };
        let (title, id) = (text_of(o, "title"), text_of(e, "id"));
        if Kind::of(&text_of(o, "kind")).is_some_and(Kind::queued)
            && !title.is_empty()
            && !id.is_empty()
        {
            ids.entry(key(&title)).or_default().push(id);
        }
    }
    ids
}

/// Every title the triage queued in state/errors.json, for the slow thread's look at main (landed.rs)
pub(crate) fn open_in_store(kept: &mut Kept, tools: &Path) -> BTreeMap<String, Open> {
    let Some(text) = kept.read(&DevHome::of(&tools).join("state/errors.json")) else {
        return BTreeMap::new();
    };
    let Ok(Value::Array(list)) = serde_json::from_str::<Value>(&text) else {
        return BTreeMap::new();
    };
    let entries: Vec<Entry> = list.iter().filter_map(|e| e.as_object().cloned()).collect();
    let ids = records_of(&entries);
    want_of(&entries)
        .into_iter()
        .map(|(t, taken)| {
            let ids = ids.get(&t).cloned().unwrap_or_default();
            (
                t,
                Open {
                    taken,
                    ids,
                    queued: true,
                },
            )
        })
        .collect()
}

/// Where a record stands: what main's commits and the item files say (`ended`), else the bug runner's lines (errors.ts
/// status()); `unsure` when queue.log is gone and nothing else says
fn status_of(
    e: &Entry,
    followed: &Followed,
    ended: &BTreeMap<String, Status>,
    unsure: bool,
) -> Status {
    let Some(o) = outcome_of(e) else {
        let again = matches!(e.get("untaken"), Some(Value::String(s)) if !s.is_empty());
        return if again { Status::Again } else { Status::Looked };
    };
    match Kind::of(&text_of(o, "kind")) {
        None => Status::Unknown,
        Some(kind) if !kind.queued() => Status::Done,
        Some(_) => {
            let title = key(&text_of(o, "title"));
            match (ended.get(&title), unsure) {
                (Some(end), _) => end.clone(),
                (None, true) => Status::Unknown,
                (None, false) => followed
                    .state
                    .get(&title)
                    .cloned()
                    .unwrap_or(Status::Queued),
            }
        }
    }
}

fn outcome_row(o: &Entry) -> Outcome {
    let word = text_of(o, "kind");
    Outcome {
        kind: Kind::of(&word).ok_or(word),
        text: text_of(o, "text"),
        title: text_of(o, "title"),
        at: text_of(o, "at"),
        fixed_in: text_of(o, "fixedIn"),
        fix: text_of(o, "fix"),
        commit: text_of(o, "commit"),
    }
}

/// A record's time (UTC, ...Z, or this Mac's) in pr-watch's words; "" when it is none
fn local(at: &str, now: &Zoned) -> String {
    iso(&at.replace('Z', "+00:00")).map_or(String::new(), |t| When::said(t, now))
}

/// The error records of state/errors.json, newest first, with where each stands and the counts. `log` is queue.log's lines
/// (`log_there`: whether the file is there). No file is no errors yet; one that is no JSON or no list is an error
pub fn read(
    kept: &mut Kept,
    tools: &Path,
    log: &[String],
    log_there: bool,
    now: &Zoned,
) -> Result<Errors, Error> {
    let path = DevHome::of(&tools).join("state/errors.json");
    let Some(file) = kept.read(&path) else {
        return if path.exists() {
            Err(Error::Unread("state/errors.json cannot be read".into()))
        } else {
            Ok(Errors {
                none_yet: true,
                ..Errors::default()
            })
        };
    };
    let found: Value = serde_json::from_str(&file)
        .map_err(|e| Error::Unread(format!("state/errors.json is not JSON: {e}")))?;
    let list = found
        .as_array()
        .ok_or_else(|| Error::Unread("state/errors.json is not a list".into()))?;
    let entries: Vec<Entry> = list.iter().filter_map(|e| e.as_object().cloned()).collect();
    let mut bad = vec![];
    if entries.len() < list.len() {
        bad.push(format!(
            "Errors: {} of state/errors.json's entries are no records",
            list.len() - entries.len()
        ));
    }
    let followed = follow(&entries, log);
    let unsure = !log_there && !followed.want.is_empty();
    if unsure {
        bad.push("Errors: queue.log is gone: where its bug stands is not known".into());
    }
    // an item that landed or was dropped outside the bug runner (by hand, from the cloud): main's own commits say so
    let ids = records_of(&entries);
    let open: BTreeMap<String, Open> = followed
        .want
        .iter()
        .filter_map(|(t, taken)| {
            let queued = match followed.state.get(t)? {
                Status::Queued => true,
                Status::Building => false,
                _ => return None,
            };
            Some((
                t.clone(),
                Open {
                    taken: *taken,
                    ids: ids.get(t).cloned().unwrap_or_default(),
                    queued,
                },
            ))
        })
        .collect();
    let ended = match landed::landed(kept, tools, &open) {
        Ok(l) => {
            bad.extend(l.bad.iter().map(|why| format!("Errors: {why}")));
            l.ended
        }
        Err(why) => {
            bad.push(format!("Errors: {why}"));
            BTreeMap::new()
        }
    };
    let mut order: Vec<(String, String, usize)> = entries
        .iter()
        .enumerate()
        .map(|(i, e)| (text_of(e, "taken"), text_of(e, "failingSince"), i))
        .collect();
    order.sort_by(|a, b| (&b.0, &b.1).cmp(&(&a.0, &a.1))); // newest first; a tie keeps the file's order
    let rows: Vec<ErrorRow> = order
        .iter()
        .map(|(_, _, i)| {
            let e = &entries[*i];
            let outcome = outcome_of(e).map(outcome_row);
            let id = text_of(e, "id");
            if let Some(Err(word)) = outcome.as_ref().map(|o| &o.kind) {
                bad.push(format!(
                    "Error {id}: kind \"{word}\" is not one the triage gives"
                ));
            }
            ErrorRow {
                when: Some(local(&text_of(e, "failingSince"), now))
                    .filter(|w| !w.is_empty())
                    .unwrap_or_else(|| local(&text_of(e, "taken"), now)),
                severity: text_of(e, "severity"),
                source: text_of(e, "source"),
                message: text_of(e, "message"),
                link: text_of(e, "link"),
                lane: text_of(e, "lane"),
                status: status_of(e, &followed, &ended, unsure),
                outcome,
                id,
            }
        })
        .collect();
    Ok(Errors {
        none_yet: rows.is_empty(),
        counts: counts_of(&rows, now),
        rows,
        bad,
    })
}

/// How many were decided today, are still going, are over, and came back in the last 7 days
fn counts_of(rows: &[ErrorRow], now: &Zoned) -> Counts {
    let today = now.strftime("%Y-%m-%d").to_string();
    let at_of = |r: &ErrorRow| r.outcome.as_ref().map(|o| o.at.clone()).unwrap_or_default();
    let week = |r: &ErrorRow| {
        iso(&at_of(r)).is_some_and(|at| now.timestamp().as_second() - at.as_second() < WEEK_SECONDS)
    };
    Counts {
        handled_today: rows.iter().filter(|r| at_of(r).starts_with(&today)).count(),
        in_progress: rows.iter().filter(|r| !r.status.finished()).count(),
        done: rows.iter().filter(|r| r.status.finished()).count(),
        came_back: rows
            .iter()
            .filter(|r| r.outcome.as_ref().is_some_and(|o| o.kind == Ok(Kind::Back)) && week(r))
            .count(),
    }
}

impl Errors {
    /// Takes the rows with these ids off at once, as `errorwatch --clear-shown` will; the counts follow
    pub fn clear(&mut self, ids: &[String], now: &Zoned) {
        self.rows.retain(|r| !ids.contains(&r.id));
        self.counts = counts_of(&self.rows, now);
    }

    /// The ids of the finished rows: what Clear done takes off the list. The store clears every entry of an id, so an id that
    /// failed again and goes on (a newer entry, not finished) is left whole
    pub fn finished(&self) -> Vec<String> {
        let going: Vec<&str> = self
            .rows
            .iter()
            .filter(|r| !r.status.finished())
            .map(|r| r.id.as_str())
            .collect();
        let mut ids: Vec<String> = vec![];
        for r in self
            .rows
            .iter()
            .filter(|r| r.status.finished() && !going.contains(&r.id.as_str()))
        {
            if !ids.contains(&r.id) {
                ids.push(r.id.clone());
            }
        }
        ids
    }
}

/// The lines for the header's "N not read": the read's reason, or each line the rows could not be read for
pub fn unread(found: &Result<Errors, Error>) -> Vec<String> {
    match found {
        Ok(errors) => errors.bad.clone(),
        Err(why) => vec![format!("Errors: {why}")],
    }
}
