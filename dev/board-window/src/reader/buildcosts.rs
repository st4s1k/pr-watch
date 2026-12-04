use super::building::Building;
use super::itemcosts::{self, Costs};
use super::items::{self, same_title, Item, Kind, Size};
use super::models;
use super::planstep;
use super::queue::QueueRow;
use super::sessions::Cost;
use super::settings::{BySizes, LaneSet};
use super::ship::ShipTimes;
use super::sources::Step;
use super::transcripts::{logs_of, read_on, Place};
use super::Kept;
use crate::cmds::devhome::DevHome;
use jiff::tz::TimeZone;
use jiff::Timestamp;
use num_traits::ToPrimitive;
use regex::Regex;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

const KEPT: usize = 60;
const NEW: usize = 2;
const ENDED: i64 = 12 * 3600;
const LAST: usize = 10;
const PLAN_MINUTES: f64 = 10.0;
const PRICES: [(&str, f64); 4] = [
    ("fable", 40.0),
    ("opus", 20.0),
    ("sonnet", 10.0),
    ("haiku", 0.5),
];

static STAMP: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(\d{4})(\d\d)(\d\d)-(\d\d)(\d\d)(\d\d)?-[^/]*$").expect("a fixed pattern")
});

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
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
struct Entry {
    units: Option<f64>,
    #[serde(default)]
    size: String,
    #[serde(default)]
    kind: String,
    #[serde(default)]
    minutes: Option<f64>,
    #[serde(default)]
    lane: String,
    #[serde(default)]
    ready: String,
    #[serde(default)]
    sid: String,
    #[serde(default)]
    model: String,
    #[serde(default)]
    effort: String,
}

pub(super) fn last_line(text: &str) -> String {
    text.lines()
        .map(str::trim)
        .rfind(|l| !l.is_empty())
        .unwrap_or("")
        .to_string()
}

pub(crate) fn round(x: f64, digits: i32) -> f64 {
    let p = 10f64.powi(digits);
    (x * p).round_ties_even() / p
}

pub(crate) fn window_pct(cost: f64, unit: f64) -> f64 {
    round(cost / unit, 1)
}

pub(super) fn span(answer: &Path) -> Option<(Timestamp, Timestamp)> {
    let c = STAMP.captures(answer.file_name()?.to_str()?)?;
    let n = |i: usize| {
        c.get(i)
            .map_or(0, |m| m.as_str().parse::<i8>().unwrap_or(0))
    };
    let date = jiff::civil::Date::new(c[1].parse().ok()?, n(2), n(3)).ok()?;
    let began = date
        .to_datetime(jiff::civil::Time::new(n(4), n(5), n(6), 0).ok()?)
        .to_zoned(TimeZone::system())
        .ok()?;
    let written = Timestamp::try_from(fs::metadata(answer).ok()?.modified().ok()?).ok()?;
    Some((began.timestamp(), written))
}

fn took(answer: &Path) -> Option<f64> {
    let (began, written) = span(answer)?;
    Some(round(
        (written.as_millisecond() - began.as_millisecond())
            .to_f64()
            .unwrap_or_default()
            / 60000.0,
        1,
    ))
}

fn plan_size(kept: &mut Kept, tools: &Path, named: &Path, answer: &Path) -> Option<String> {
    let said = kept.read(named).unwrap_or_default();
    let (lane, title) = planstep::lane_and_title(&said)?;
    let lane = if lane == "tests" { "testfix" } else { lane };
    let ended = !kept.read(answer).unwrap_or_default().trim().is_empty();
    ended.then(|| tagged(kept, tools, lane, title).0)
}

pub(super) fn plan_minutes(kept: &mut Kept, tools: &Path, size: &str) -> f64 {
    let home = DevHome::of(tools);
    let answers = home.join("sessions");
    let file = home.join("state").join(".board-plan-sizes.json");
    let mut sizes: BTreeMap<String, String> = stored(kept, &file);
    let names = planstep::items_in(&answers);
    let names = &names[names.len().saturating_sub(KEPT)..];
    let before = sizes.len();
    sizes.retain(|n, _| names.contains(n));
    let mut changed = sizes.len() != before;
    let mut took_each = vec![];
    for name in names {
        let answer = answers.join(name.trim_end_matches(".item"));
        if !sizes.contains_key(name) {
            let Some(found) = plan_size(kept, tools, &answers.join(name), &answer) else {
                continue;
            };
            sizes.insert(name.clone(), found);
            changed = true;
        }
        if sizes.get(name).is_some_and(|s| s == size) {
            took_each.extend(took(&answer));
        }
    }
    if changed {
        keep(&file, &sizes);
    }
    middle(took_each).map_or(PLAN_MINUTES, |m| round(m, 0))
}

pub(super) fn logs(claude: &Path, sid: &str) -> Vec<PathBuf> {
    if sid.is_empty() {
        vec![]
    } else {
        logs_of(claude, sid, "")
    }
}

pub(super) fn units_of(logs: &[PathBuf]) -> Option<f64> {
    let mut raw = 0.0;
    for log in logs {
        let mut place = Place::default();
        read_on(log, &mut place);
        if place.at != fs::metadata(log).ok()?.len() {
            return None;
        }
        raw += place.units;
    }
    Some(raw / 1e6)
}

fn named_cost(kept: &mut Kept, answers: &Path, claude: &Path, how: &[&str]) -> Option<f64> {
    let names = [how.get(3), how.get(4)]
        .into_iter()
        .flatten()
        .flat_map(|l| l.split_whitespace());
    let ok = |n: &&str| {
        n.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
    };
    let mut total = 0.0;
    for name in names.filter(ok) {
        let sid = last_line(
            &kept
                .read(&answers.join(format!("{name}.sid")))
                .unwrap_or_default(),
        );
        total += units_of(&logs(claude, &sid))?;
    }
    Some(total)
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

fn tagged(kept: &mut Kept, tools: &Path, lane: &str, item: &str) -> (String, String) {
    item_of(kept, tools, lane, item).map_or_else(Default::default, |i| {
        (i.size.word().to_string(), i.kind.word().to_string())
    })
}

fn age(path: &Path, now: Timestamp) -> Option<i64> {
    let written = Timestamp::try_from(fs::metadata(path).ok()?.modified().ok()?).ok()?;
    Some(now.as_second() - written.as_second())
}

fn ran_by(how: &str) -> (String, String) {
    let (model, effort) = models::ran(how);
    if models::ALIASES.contains(&model.as_str()) {
        (model, effort)
    } else {
        Default::default()
    }
}

fn how_of(kept: &mut Kept, answer: &Path) -> String {
    kept.read(&PathBuf::from(format!("{}.how", answer.display())))
        .unwrap_or_default()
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
    let sid_file = PathBuf::from(format!("{}.sid", answer.display()));
    let Some(ready) = result.strip_prefix("READY ") else {
        let old = age(answer, now)
            .or_else(|| age(&sid_file, now))
            .is_none_or(|a| a > ENDED);
        return (!result.is_empty() || old).then(Entry::default);
    };
    let item = ready.split_once(' ').map_or("", |(_, rest)| rest);
    let sid = last_line(&kept.read(&sid_file).unwrap_or_default());
    let own = logs(claude, &sid);
    if own.is_empty() {
        return Some(Entry::default());
    }
    let how_text = how_of(kept, answer);
    let how: Vec<&str> = how_text.lines().collect();
    let named = named_cost(kept, &DevHome::of(tools).join("sessions"), claude, &how);
    let Some(units) = units_of(&own).zip(named).map(|(own, named)| own + named) else {
        return Some(Entry::default());
    };
    let lane = lane_of(&how);
    let (size, kind) = tagged(kept, tools, lane, item);
    let (model, effort) = ran_by(&how_text);
    Some(Entry {
        units: Some(units),
        size,
        kind,
        minutes: took(answer),
        lane: lane.into(),
        ready: ready.into(),
        sid,
        model,
        effort,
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
    let how_text = how_of(kept, answer);
    entry.lane = lane_of(&how_text.lines().collect::<Vec<_>>()).to_string();
    entry.ready = ready.to_string();
    entry.sid = last_line(
        &kept
            .read(&PathBuf::from(format!("{}.sid", answer.display())))
            .unwrap_or_default(),
    );
    true
}

fn stored<T: DeserializeOwned>(kept: &mut Kept, file: &Path) -> BTreeMap<String, T> {
    kept.json(file)
        .and_then(|j| serde_json::from_value(j).ok())
        .unwrap_or_default()
}

fn keep<T: Serialize>(file: &Path, entries: &BTreeMap<String, T>) {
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
    let mut names: Vec<String> = fs::read_dir(&answers)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .collect();
    names.retain(|n| n.ends_with("-build.txt.sid") && !n.starts_with('.'));
    names
        .iter_mut()
        .for_each(|n| n.truncate(n.len() - ".sid".len()));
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
            entry.minutes = took(&answers.join(name));
            changed |= entry.minutes.is_some();
        }
        if entry.ready.is_empty() || entry.sid.is_empty() {
            changed |= fill(kept, &answers.join(name), entry);
        }
        if entry.model.is_empty() {
            (entry.model, entry.effort) = ran_by(&how_of(kept, &answers.join(name)));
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
    if changed {
        store.retain(|n, _| names.contains(n));
        keep(&costs, &store);
    }
    let built = |e: &Entry| {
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
        })
    };
    names
        .iter()
        .filter_map(|n| store.get(n))
        .filter_map(built)
        .collect()
}

pub(super) fn like(of: (&str, &str), size: &str, kind: &str, level: usize) -> bool {
    match level {
        0 => !size.is_empty() && of.0 == size && of.1 == kind,
        1 => !size.is_empty() && of.0 == size,
        _ => true,
    }
}

pub(super) fn middle(xs: Vec<f64>) -> Option<f64> {
    let last = &xs[xs.len().saturating_sub(LAST)..];
    (!last.is_empty()).then(|| ShipTimes::median(last))
}

pub fn ratio(item: &str, other: &str) -> f64 {
    let price = |model: &str| {
        PRICES
            .iter()
            .find(|(alias, _)| model.contains(alias))
            .map(|(_, price)| *price)
    };
    price(item)
        .zip(price(other))
        .map_or(1.0, |(item, other)| item / other)
}

pub fn expected(builds: &[Built], size: &str, kind: &str, by: (&str, &str)) -> Option<f64> {
    let (model, effort) = by;
    let same = |b: &Built| !model.is_empty() && b.model == model;
    let exact = |b: &Built| same(b) && b.effort == effort;
    let units = |level, of: &dyn Fn(&Built) -> bool| {
        middle(
            builds
                .iter()
                .filter(|b| like((&b.size, &b.kind), size, kind, level) && of(b))
                .map(|b| b.units)
                .collect(),
        )
    };
    let others = |level| {
        middle(
            builds
                .iter()
                .filter(|b| like((&b.size, &b.kind), size, kind, level) && !same(b))
                .map(|b| b.units * ratio(model, &b.model))
                .collect(),
        )
    };
    units(0, &exact)
        .or_else(|| units(1, &exact))
        .or_else(|| units(0, &same))
        .or_else(|| units(1, &same))
        .or_else(|| others(0))
        .or_else(|| others(1))
        .or_else(|| units(2, &same))
        .or_else(|| others(2))
        .map(|m| round(m, 2))
}

pub fn minutes_of(builds: &[Built], size: &str, kind: &str) -> Option<f64> {
    let timed = |level| {
        middle(
            builds
                .iter()
                .filter(|b| like((&b.size, &b.kind), size, kind, level))
                .filter_map(|b| b.minutes)
                .collect(),
        )
    };
    (0..2).find_map(timed).map(|m| round(m, 0))
}

pub fn price(
    rows: &mut [QueueRow],
    built: &[Built],
    items: &Costs,
    usual: Option<f64>,
    unit: Option<f64>,
    building: Option<&Building>,
    set: (&LaneSet, &BySizes),
) {
    for row in rows.iter_mut() {
        let (size, kind) = (
            row.size.map_or("", Size::word),
            row.kind.as_ref().map_or("", Kind::word),
        );
        let by = set
            .0
            .resolved(set.1, Step::Subscription.word(), "build", size);
        row.cost = itemcosts::estimate(items, built, size, kind, (&by.0, &by.1));
        row.window_pct = row
            .cost
            .zip(unit)
            .map(|(cost, unit)| window_pct(cost, unit));
        row.minutes = minutes_of(built, size, kind)
            .or(usual)
            .filter(|m| *m != 0.0);
        if let (true, Some(b)) = (row.building, building) {
            row.spent = match b.cost {
                Ok(Cost::Units(u)) => Some(u),
                _ => None,
            };
            row.ran = Some(b.ran);
        }
    }
}
