pub use super::estimate::{PriceOn, RowEstimate};
use super::items::{self, same_title, Item};
use super::quotabackfill::QuotaBackfill;
use super::sessionlog::SessionLog;
pub(super) use super::sessionlog::SessionSpan;
use super::sources::Step;
use super::Kept;
use crate::cmds::devhome::DevHome;
use jiff::Timestamp;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

thread_local! {
    static SPAN_READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

pub(crate) fn count_quota_span_read() {
    SPAN_READS.with(|c| c.set(c.get() + 1));
}

pub(crate) fn quota_span_reads() -> usize {
    SPAN_READS.with(std::cell::Cell::get)
}

pub const OLD_CUTOFF: &str = "20261204-141500";
pub(super) const QUOTA_VERSION: u8 = 2;
const KEPT: usize = 60;
const NEW: usize = 2;
const ENDED: i64 = 12 * 3600;

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Built {
    pub units: f64,
    pub size: String,
    pub kind: String,
    pub minutes: Option<f64>,
    pub lane: String,
    pub ready: String,
    pub sid: String,
    pub model: String,
    pub effort: String,
    pub source: Step,
    pub usd: Option<f64>,
    pub quota_pct: Option<f64>,
    pub live: PathBuf,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub(super) struct Entry {
    pub(super) units: Option<f64>,
    #[serde(default)]
    pub(super) size: String,
    #[serde(default)]
    pub(super) kind: String,
    #[serde(default)]
    pub(super) minutes: Option<f64>,
    #[serde(default)]
    pub(super) lane: String,
    #[serde(default)]
    pub(super) ready: String,
    #[serde(default)]
    pub(super) sid: String,
    #[serde(default)]
    pub(super) model: String,
    #[serde(default)]
    pub(super) effort: String,
    #[serde(default)]
    pub(super) source: String,
    #[serde(default)]
    pub(super) usd: Option<f64>,
    #[serde(default)]
    pub(super) quota_pct: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) quota_checked_at: Option<i64>,
    #[serde(default)]
    pub(super) quota_version: u8,
    #[serde(flatten)]
    pub(super) extra: BTreeMap<String, Value>,
}

pub(super) fn item_of(kept: &mut Kept, tools: &Path, lane: &str, title: &str) -> Option<Item> {
    let folder = match lane {
        "bugs" => "bugs",
        "testfix" => "tests",
        "tools" => "tools",
        "refactor" => "refactor",
        _ => "app",
    };
    [folder.to_string(), format!("done/{folder}")]
        .into_iter()
        .find_map(|sub| {
            let found = items::fields_in(kept, &DevHome::of(tools).join("queue"), &sub);
            found
                .rows
                .into_iter()
                .find(|(i, _, _)| same_title(&i.title, title))
                .map(|(i, _, _)| i)
        })
}

pub(super) fn tagged(kept: &mut Kept, tools: &Path, lane: &str, item: &str) -> (String, String) {
    item_of(kept, tools, lane, item).map_or_else(Default::default, |i| {
        (i.size.word().to_string(), i.kind.word().to_string())
    })
}

fn age(path: &Path, now: Timestamp) -> Option<i64> {
    let written = Timestamp::try_from(fs::metadata(path).ok()?.modified().ok()?).ok()?;
    Some(now.as_second() - written.as_second())
}

fn read_build(
    kept: &mut Kept,
    tools: &Path,
    claude: &Path,
    answer: &Path,
    now: Timestamp,
) -> Option<Entry> {
    let said = kept.read(answer).unwrap_or_default();
    let result = said
        .lines()
        .rfind(|l| {
            ["READY ", "WAITING ", "FAILED ", "PARKED "]
                .iter()
                .any(|p| l.starts_with(p))
        })
        .unwrap_or("");
    let sid_file = SessionLog::beside(answer, ".sid");
    let Some(ready) = result.strip_prefix("READY ") else {
        let old = age(answer, now)
            .or_else(|| age(&sid_file, now))
            .is_none_or(|a| a > ENDED);
        return (!result.is_empty() || old).then(Entry::default);
    };
    let item = ready.split_once(' ').map_or("", |(_, rest)| rest);
    let sid = SessionLog::last_line(&kept.read(&sid_file).unwrap_or_default());
    let how_text = SessionLog::how_of(kept, answer);
    let how: Vec<&str> = how_text.lines().collect();
    let (model, effort) = SessionLog::model_and_effort(answer, &how_text);
    let name = answer.file_name().map_or("", |n| n.to_str().unwrap_or(""));
    let source = SessionLog::infer_source(name, answer, ready, "", &model);
    let brain = SessionLog::brain_dir();
    let answers = DevHome::of(tools).join("sessions");
    let Some((units, usd)) =
        SessionLog::build_cost(kept, &answers, answer, claude, &brain, source, &model)
    else {
        return Some(Entry::default());
    };
    let lane = lane_of(&how);
    let (size, kind) = tagged(kept, tools, lane, item);
    Some(Entry {
        units: Some(units),
        size,
        kind,
        minutes: SessionLog::took(answer),
        lane: lane.into(),
        ready: ready.into(),
        sid,
        model,
        effort,
        source: source.word().into(),
        usd,
        quota_pct: None,
        quota_checked_at: None,
        quota_version: QUOTA_VERSION,
        extra: BTreeMap::new(),
    })
}

fn lane_of<'a>(how: &[&'a str]) -> &'a str {
    how.get(1).map_or("", |l| l.trim())
}

fn fill(kept: &mut Kept, answer: &Path, entry: &mut Entry) -> bool {
    let said = kept.read(answer).unwrap_or_default();
    let Some(ready) = said
        .lines()
        .rfind(|l| l.starts_with("READY "))
        .and_then(|l| l.strip_prefix("READY "))
    else {
        return false;
    };
    let how_text = SessionLog::how_of(kept, answer);
    entry.lane = lane_of(&how_text.lines().collect::<Vec<_>>()).to_string();
    entry.ready = ready.to_string();
    entry.sid = SessionLog::last_line(
        &kept
            .read(&PathBuf::from(format!("{}.sid", answer.display())))
            .unwrap_or_default(),
    );
    true
}

pub(super) fn stored<T: DeserializeOwned>(kept: &mut Kept, file: &Path) -> BTreeMap<String, T> {
    kept.json(file)
        .and_then(|j| serde_json::from_value(j).ok())
        .unwrap_or_default()
}

pub(super) fn keep<T: Serialize>(file: &Path, entries: &BTreeMap<String, T>) {
    super::kept::save(file, &serde_json::to_string(entries).unwrap_or_default());
}

pub fn read(kept: &mut Kept, tools: &Path, claude: &Path) -> Vec<Built> {
    read_at(kept, tools, claude, Timestamp::now())
}

pub fn read_at(kept: &mut Kept, tools: &Path, claude: &Path, now: Timestamp) -> Vec<Built> {
    let (state, answers) = (
        DevHome::of(tools).join("state"),
        DevHome::of(tools).join("sessions"),
    );
    let costs = state.join(".board-build-costs.json");
    let mut store: BTreeMap<String, Entry> = stored(kept, &costs);
    let listed = kept.listed.names(&answers);
    let mut names: Vec<String> = listed
        .iter()
        .filter(|n| n.ends_with("-build.txt.sid") && !n.starts_with('.'))
        .cloned()
        .collect();
    for n in &mut names {
        n.truncate(n.len() - ".sid".len());
    }
    names.sort();
    names.drain(..names.len().saturating_sub(KEPT));
    let mut changed = store.keys().any(|n| !names.contains(n));
    for name in &names {
        let Some(entry) = store.get_mut(name).filter(|e| {
            e.units.is_some()
                && (e.minutes.is_none()
                    || e.ready.is_empty()
                    || e.sid.is_empty()
                    || e.model.is_empty())
        }) else {
            continue;
        };
        if entry.minutes.is_none() {
            entry.minutes = SessionLog::took(&answers.join(name));
            changed |= entry.minutes.is_some();
        }
        if entry.ready.is_empty() || entry.sid.is_empty() {
            changed |= fill(kept, &answers.join(name), entry);
        }
        if entry.model.is_empty() {
            (entry.model, entry.effort) =
                SessionLog::ran_by(&SessionLog::how_of(kept, &answers.join(name)));
            changed |= !entry.model.is_empty();
        }
    }
    let mut read = 0;
    let fresh: Vec<&String> = names
        .iter()
        .rev()
        .filter(|n| !store.contains_key(*n))
        .collect();
    for name in fresh {
        if read >= NEW {
            break;
        }
        let Some(entry) = read_build(kept, tools, claude, &answers.join(name), now) else {
            continue;
        };
        read += usize::from(entry.units.is_some());
        store.insert(name.clone(), entry);
        changed = true;
    }
    if QuotaBackfill::backfill_build_quota(kept, &state, &answers, claude, &names, &mut store) {
        changed = true;
    }
    if changed {
        store.retain(|n, _| names.contains(n));
        keep(&costs, &store);
    }
    let built = |name: &String, e: &Entry| {
        let source =
            SessionLog::infer_source(name, &answers.join(name), &e.ready, &e.source, &e.model);
        let live_path = SessionLog::beside(&answers.join(name), ".live");
        let live = if source.is_agy() && live_path.is_file() {
            live_path
        } else {
            PathBuf::new()
        };
        Some(Built {
            units: e.units?,
            size: e.size.clone(),
            kind: e.kind.clone(),
            minutes: e.minutes,
            lane: e.lane.clone(),
            ready: e.ready.clone(),
            sid: e.sid.clone(),
            model: e.model.clone(),
            effort: e.effort.clone(),
            source,
            usd: e.usd,
            quota_pct: e.quota_pct,
            live,
        })
    };
    names
        .iter()
        .filter_map(|n| store.get(n).and_then(|e| built(n, e)))
        .collect()
}
