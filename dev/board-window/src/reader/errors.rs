use super::holds::iso;
use super::items::dots_off;
use super::landed::{self, Open};
use super::lanes::{stamp_at, text as after_stamp};
use super::when::When;
use super::Kept;
use crate::cmds::devhome::DevHome;
use crate::errors::watch::{AGAIN, CHECKED, CHECKED_SHOWN, CHECK_FRESH, CHECK_NOW};
use crate::watchdog::flowlook::{FlowLook, FILE as FLOW_FILE};
use crate::Error;
use jiff::Zoned;
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::LazyLock;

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

    fn queued(self) -> bool {
        matches!(self, Kind::Bug | Kind::Back)
    }
}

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

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub enum Status {
    Looked,
    Again(String),
    Done,
    Queued,
    Building,
    Shipping,
    Pushed,
    Fixed(String),
    Unreleased,
    Parked,
    Dropped,
    Watching,
    Unknown,
}

impl Status {
    pub fn words(&self) -> String {
        match self {
            Status::Looked => "being looked at".into(),
            Status::Again(why) if !why.is_empty() => why.clone(),
            Status::Again(_) => AGAIN.into(),
            Status::Done => "done".into(),
            Status::Queued => "queued".into(),
            Status::Building => "building".into(),
            Status::Shipping => "shipping".into(),
            Status::Pushed => "pushed".into(),
            Status::Fixed(tag) => format!("fixed in {tag}"),
            Status::Unreleased => "fixed, not released yet".into(),
            Status::Parked => "parked".into(),
            Status::Dropped => "dropped".into(),
            Status::Watching => "watching".into(),
            Status::Unknown => "unknown".into(),
        }
    }

    pub fn finished(&self) -> bool {
        matches!(
            self,
            Status::Done | Status::Fixed(_) | Status::Unreleased | Status::Parked | Status::Dropped
        )
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct ErrorRow {
    pub id: String,
    #[serde(default)]
    pub failing_since: String,
    pub when: String,
    pub severity: String,
    pub source: String,
    pub message: String,
    pub link: String,
    pub lane: String,
    pub outcome: Option<Outcome>,
    pub status: Status,
}

impl ErrorRow {
    pub fn clear_key(&self) -> String {
        if self.failing_since.is_empty() {
            self.id.clone()
        } else {
            format!("{}@{}", self.id, self.failing_since)
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct Counts {
    pub handled_today: usize,
    pub in_progress: usize,
    pub done: usize,
    pub came_back: usize,
    pub flow: usize,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Errors {
    pub rows: Vec<ErrorRow>,
    pub counts: Counts,
    pub none_yet: bool,
    #[serde(default)]
    pub bad: Vec<String>,
    #[serde(default)]
    pub checking: bool,
    #[serde(default)]
    pub no_new: bool,
}

#[derive(Deserialize)]
struct Checked {
    at: String,
    new: usize,
}

type Entry = Map<String, Value>;

const WEEK_SECONDS: i64 = 7 * 24 * 3600;

static RELEASED: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"^\s+released (v\S+)"));
static PUSHED: LazyLock<&'static Regex> = LazyLock::new(|| {
    lazy_regex::regex!(r"^\s+(pushed \w+ to main|nothing to release|release v\S+ failed)")
});
static PARKED: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r#"^\s+parked "(.+?)":"#));

fn text_of(e: &Entry, key: &str) -> String {
    e.get(key).and_then(Value::as_str).unwrap_or("").to_string()
}

fn outcome_of(e: &Entry) -> Option<&Entry> {
    e.get("outcome").and_then(Value::as_object)
}

pub(crate) fn key(title: &str) -> String {
    dots_off(title.trim()).trim().to_string()
}

struct Followed {
    state: BTreeMap<String, Status>,
    want: BTreeMap<String, i64>,
}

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

fn follow(entries: &[Entry], log: &[String]) -> Followed {
    let want = want_of(entries);
    let mut state: BTreeMap<String, Status> =
        want.keys().map(|t| (t.clone(), Status::Queued)).collect();
    if want.is_empty() {
        return Followed { state, want };
    }
    let fixed = |state: &mut BTreeMap<String, Status>, titles: &BTreeSet<String>, tag: &str| {
        for t in titles {
            state.insert(t.clone(), Status::Fixed(tag.to_string()));
        }
    };
    let mut cur: Option<String> = None;
    let (mut shipping, mut unreleased): (BTreeSet<String>, BTreeSet<String>) = Default::default();
    for l in log {
        let Some(at) = stamp_at(l).map(jiff::Timestamp::as_second) else {
            continue;
        };
        let line = after_stamp(l);
        let Some(text) = line.strip_prefix("[bugs] ") else {
            if let Some(c) = RELEASED.captures(line) {
                fixed(&mut state, &unreleased, &c[1]);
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
            state.insert(cur.clone().unwrap_or_default(), Status::Queued);
        } else if let Some(tag) = released {
            fixed(
                &mut state,
                &shipping.union(&unreleased).cloned().collect(),
                &tag,
            );
            shipping.clear();
            unreleased.clear();
        } else if PUSHED.is_match(text) {
            for t in &shipping {
                state.insert(t.clone(), Status::Pushed);
            }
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

pub(crate) fn open_in_store(kept: &mut Kept, tools: &Path) -> BTreeMap<String, Open> {
    let Some(text) = kept.read(&DevHome::of(tools).join("state/errors.json")) else {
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

fn status_of(
    e: &Entry,
    followed: &Followed,
    ended: &BTreeMap<String, Status>,
    unsure: bool,
) -> Status {
    let Some(o) = outcome_of(e) else {
        let again = matches!(e.get("untaken"), Some(Value::String(s)) if !s.is_empty());
        return if again {
            Status::Again(text_of(e, "why"))
        } else {
            Status::Looked
        };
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

fn local(at: &str, now: &Zoned) -> String {
    iso(&at.replace('Z', "+00:00")).map_or(String::new(), |t| When::said(t, now))
}

fn flow_rows(kept: &mut Kept, tools: &Path, now: &Zoned) -> Vec<ErrorRow> {
    let text = kept
        .read(&DevHome::of(tools).join("state").join(FLOW_FILE))
        .unwrap_or_default();
    FlowLook::of(&text)
        .signals
        .into_iter()
        .map(|s| ErrorRow {
            id: format!("flow:{}", s.id),
            failing_since: String::new(),
            when: local(&s.first, now),
            severity: "flow".into(),
            source: "flow look".into(),
            message: s.line.strip_prefix("Flow: ").unwrap_or(&s.line).to_string(),
            link: String::new(),
            lane: String::new(),
            outcome: None,
            status: Status::Watching,
        })
        .collect()
}

fn check_state(kept: &mut Kept, tools: &Path, now: &Zoned, bad: &mut Vec<String>) -> (bool, bool) {
    let state = DevHome::of(tools).join("state");
    let checking = match kept.there(&state.join(CHECK_NOW), &format!("state/{CHECK_NOW}")) {
        Ok(Some(text)) => {
            if let Some(at) = iso(text.trim()) {
                now.timestamp().duration_since(at).as_secs_f64() < CHECK_FRESH
            } else {
                bad.push(format!("Errors: state/{CHECK_NOW} is not a time"));
                false
            }
        }
        Ok(None) => false,
        Err(e) => {
            bad.push(format!("Errors: {e}"));
            false
        }
    };
    let no_new = match kept.there(&state.join(CHECKED), &format!("state/{CHECKED}")) {
        Ok(Some(text)) => match serde_json::from_str::<Checked>(&text) {
            Ok(c) => {
                if let Some(at) = iso(&c.at) {
                    !checking
                        && c.new == 0
                        && now.timestamp().duration_since(at).as_secs_f64() < CHECKED_SHOWN
                } else {
                    bad.push(format!("Errors: state/{CHECKED} has no valid time"));
                    false
                }
            }
            Err(e) => {
                bad.push(format!("Errors: state/{CHECKED} is not JSON: {e}"));
                false
            }
        },
        Ok(None) => false,
        Err(e) => {
            bad.push(format!("Errors: {e}"));
            false
        }
    };
    (checking, no_new)
}

pub fn read(
    kept: &mut Kept,
    tools: &Path,
    log: &[String],
    log_there: bool,
    now: &Zoned,
) -> Result<Errors, Error> {
    let path = DevHome::of(tools).join("state/errors.json");
    let flow = flow_rows(kept, tools, now);
    let mut bad = crate::topics::invalid_states(tools);
    let (checking, no_new) = check_state(kept, tools, now, &mut bad);
    let Some(file) = kept.there(&path, "state/errors.json")? else {
        return Ok(Errors {
            none_yet: flow.is_empty(),
            counts: counts_of(&flow, now),
            rows: flow,
            bad,
            checking,
            no_new,
        });
    };
    let found: Value = serde_json::from_str(&file)
        .map_err(|e| Error::Unread(format!("state/errors.json is not JSON: {e}")))?;
    let list = found
        .as_array()
        .ok_or_else(|| Error::Unread("state/errors.json is not a list".into()))?;
    let entries: Vec<Entry> = list.iter().filter_map(|e| e.as_object().cloned()).collect();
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
    order.sort_by(|a, b| (&b.0, &b.1).cmp(&(&a.0, &a.1)));
    let rows: Vec<ErrorRow> = flow
        .into_iter()
        .chain(order.iter().map(|(_, _, i)| {
            let e = &entries[*i];
            let outcome = outcome_of(e).map(outcome_row);
            let id = text_of(e, "id");
            if let Some(Err(word)) = outcome.as_ref().map(|o| &o.kind) {
                bad.push(format!(
                    "Error {id}: kind \"{word}\" is not one the triage gives"
                ));
            }
            let failing_since = text_of(e, "failingSince");
            ErrorRow {
                when: Some(local(&failing_since, now))
                    .filter(|w| !w.is_empty())
                    .unwrap_or_else(|| local(&text_of(e, "taken"), now)),
                failing_since,
                severity: text_of(e, "severity"),
                source: text_of(e, "source"),
                message: text_of(e, "message"),
                link: text_of(e, "link"),
                lane: text_of(e, "lane"),
                status: status_of(e, &followed, &ended, unsure),
                outcome,
                id,
            }
        }))
        .collect();
    Ok(Errors {
        none_yet: rows.is_empty(),
        counts: counts_of(&rows, now),
        rows,
        bad,
        checking,
        no_new,
    })
}

fn counts_of(rows: &[ErrorRow], now: &Zoned) -> Counts {
    let today = now.strftime("%Y-%m-%d").to_string();
    let at_of = |r: &ErrorRow| r.outcome.as_ref().map(|o| o.at.clone()).unwrap_or_default();
    let week = |r: &ErrorRow| {
        iso(&at_of(r)).is_some_and(|at| now.timestamp().as_second() - at.as_second() < WEEK_SECONDS)
    };
    Counts {
        handled_today: rows.iter().filter(|r| at_of(r).starts_with(&today)).count(),
        in_progress: rows
            .iter()
            .filter(|r| !r.status.finished() && r.status != Status::Watching)
            .count(),
        flow: rows.iter().filter(|r| r.status == Status::Watching).count(),
        done: rows.iter().filter(|r| r.status.finished()).count(),
        came_back: rows
            .iter()
            .filter(|r| r.outcome.as_ref().is_some_and(|o| o.kind == Ok(Kind::Back)) && week(r))
            .count(),
    }
}

impl Errors {
    pub fn clear(&mut self, ids: &[String], now: &Zoned) {
        self.rows.retain(|r| {
            !ids.iter().any(|arg| match arg.split_once('@') {
                Some((id, since)) => r.id == id && r.failing_since == since,
                None => r.id == *arg,
            })
        });
        self.counts = counts_of(&self.rows, now);
    }

    pub fn finished(&self) -> Vec<String> {
        let mut keys: Vec<String> = vec![];
        for r in self.rows.iter().filter(|r| r.status.finished()) {
            let key = r.clear_key();
            if !keys.contains(&key) {
                keys.push(key);
            }
        }
        keys
    }
}

pub fn unread_line(why: &Error) -> String {
    let raw = why.to_string();
    let cause = raw
        .trim()
        .strip_prefix("errors:")
        .unwrap_or(raw.trim())
        .trim();
    let cause = cause
        .strip_prefix("state/errors.json:")
        .or_else(|| cause.strip_prefix("state/errors.json"))
        .unwrap_or(cause)
        .trim();
    format!(
        "Errors: state/errors.json is not read ({cause}). Fix or remove it; restarting the errors loop writes a fresh one."
    )
}

pub fn unread(found: &Result<Errors, Error>) -> Vec<String> {
    match found {
        Ok(errors) => errors.bad.clone(),
        Err(why) => vec![unread_line(why)],
    }
}
