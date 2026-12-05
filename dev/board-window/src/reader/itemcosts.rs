use super::buildcosts::{self, Built};
use super::items::Item;
use super::ship::ShipTimes;
use super::usage;
use super::Kept;
use crate::cmds::devhome::DevHome;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const SIZES: [&str; 4] = ["S", "M", "L", "XL"];
const DAYS: i64 = 14;
const NONE: &str = "–";

pub type Costs = BTreeMap<String, ItemCost>;

pub struct Spent<'a> {
    pub built: &'a [Built],
    pub items: &'a Costs,
}

impl Spent<'_> {
    pub fn estimate(&self, size: &str, kind: &str, by: (&str, &str)) -> Option<f64> {
        estimate(self.items, self.built, size, kind, by)
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct ItemCost {
    pub size: String,
    pub kind: String,
    pub lane: String,
    pub started: String,
    pub shipped: String,
    pub estimate_units: Option<f64>,
    pub estimate_pct: Option<f64>,
    pub real_units: Option<f64>,
    pub real_pct: Option<f64>,
    pub sessions: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct SizeRow {
    pub size: String,
    pub items: usize,
    pub estimate: String,
    pub real: String,
}

pub fn start(
    rec: &mut Costs,
    item: &Item,
    answer: &str,
    estimate: Option<f64>,
    unit: Option<f64>,
    now: Timestamp,
) {
    let row = rec.entry(item.id.clone()).or_insert_with(|| ItemCost {
        size: item.size.word().into(),
        kind: item.kind.word().into(),
        lane: item.lane.clone(),
        started: now.to_string(),
        estimate_units: estimate,
        estimate_pct: estimate
            .zip(unit)
            .map(|(e, u)| buildcosts::window_pct(e, u)),
        ..ItemCost::default()
    });
    push(row, answer);
}

fn push(row: &mut ItemCost, answer: &str) {
    if !row.sessions.iter().any(|a| a == answer) {
        row.sessions.push(answer.into());
    }
}

pub fn ship(
    rec: &mut Costs,
    id: &str,
    now: Timestamp,
    unit: Option<f64>,
    sid_of: &dyn Fn(&str) -> String,
    units: &dyn Fn(&str) -> Option<f64>,
) {
    let Some(row) = rec.get_mut(id) else { return };
    let mut sids: Vec<String> = row
        .sessions
        .iter()
        .map(|a| sid_of(a))
        .filter(|s| !s.is_empty())
        .collect();
    sids.sort();
    sids.dedup();
    let total: Option<Vec<f64>> = sids.iter().map(|s| units(s)).collect();
    row.shipped = now.to_string();
    row.real_units = total
        .filter(|_| !sids.is_empty())
        .map(|t| buildcosts::round(t.iter().sum(), 2));
    row.real_pct = row
        .real_units
        .zip(unit)
        .map(|(r, u)| buildcosts::window_pct(r, u));
}

pub fn estimate(
    rec: &Costs,
    built: &[Built],
    size: &str,
    kind: &str,
    by: (&str, &str),
) -> Option<f64> {
    let mut done: Vec<&ItemCost> = rec
        .values()
        .filter(|r| !r.shipped.is_empty() && measured(r.real_units).is_some())
        .collect();
    done.sort_by(|a, b| a.shipped.cmp(&b.shipped));
    let est = (0..3)
        .find_map(|level| {
            let xs: Vec<f64> = done
                .iter()
                .filter(|r| buildcosts::like((&r.size, &r.kind), size, kind, level))
                .filter_map(|r| r.real_units)
                .collect();
            buildcosts::middle(&xs)
        })
        .map(|m| buildcosts::round(m, 2))
        .or_else(|| buildcosts::expected(built, size, kind, by));
    let Some(floor) = size_floor(&done, size) else {
        return est;
    };
    Some(est.map_or(floor, |e| e.max(floor)))
}

const SHOWN: usize = 30;
const RECENT: usize = 10;
const MIN_SHIPPED: usize = 5;

fn size_floor(done: &[&ItemCost], size: &str) -> Option<f64> {
    if size.is_empty() {
        return None;
    }
    let of_size: Vec<f64> = done
        .iter()
        .filter(|r| buildcosts::like((&r.size, &r.kind), size, "", 1))
        .filter_map(|r| r.real_units)
        .collect();
    if of_size.len() >= MIN_SHIPPED {
        return None;
    }
    buildcosts::middle(&of_size).map(|m| buildcosts::round(m, 2))
}

fn measured(x: Option<f64>) -> Option<f64> {
    x.filter(|u| *u > 0.0)
}

pub fn error_pct(estimate: Option<f64>, real: Option<f64>) -> Option<f64> {
    let (est, real) = (measured(estimate)?, measured(real)?);
    Some((real - est) / est * 100.0)
}

fn pct(units: Option<f64>, stored: Option<f64>, unit: Option<f64>) -> Option<f64> {
    match unit.filter(|u| *u > 0.0) {
        Some(u) => measured(units).map(|x| buildcosts::round(x / u, 2)),
        None => measured(stored),
    }
}

fn middle_text(xs: &[f64]) -> String {
    if xs.is_empty() {
        NONE.into()
    } else {
        format!("{} %", buildcosts::round(ShipTimes::median(xs), 2))
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct ChartRow {
    pub id: String,
    pub size: String,
    pub shipped: String,
    pub estimate: Option<f64>,
    pub real: Option<f64>,
    pub error: Option<f64>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct History {
    pub rows: Vec<ChartRow>,
    pub median: Option<f64>,
    pub last10: Option<f64>,
}

fn middle_of(rows: &[ChartRow]) -> Option<f64> {
    let xs: Vec<f64> = rows.iter().filter_map(|r| r.error).collect();
    (!xs.is_empty()).then(|| ShipTimes::median(&xs))
}

pub fn history(rec: &Costs, unit: Option<f64>) -> History {
    let mut done: Vec<(&String, &ItemCost)> =
        rec.iter().filter(|(_, r)| !r.shipped.is_empty()).collect();
    done.sort_by(|a, b| a.1.shipped.cmp(&b.1.shipped));
    let rows: Vec<ChartRow> = done[done.len().saturating_sub(SHOWN)..]
        .iter()
        .map(|(id, r)| ChartRow {
            id: (*id).clone(),
            size: r.size.clone(),
            shipped: r.shipped.clone(),
            estimate: pct(r.estimate_units, r.estimate_pct, unit),
            real: pct(r.real_units, r.real_pct, unit),
            error: error_pct(r.estimate_units, r.real_units),
        })
        .collect();
    History {
        median: middle_of(&rows),
        last10: middle_of(&rows[rows.len().saturating_sub(RECENT)..]),
        rows,
    }
}

pub fn table(rec: &Costs, now: Timestamp, unit: Option<f64>) -> Vec<SizeRow> {
    let recent = |r: &&ItemCost| {
        r.shipped
            .parse::<Timestamp>()
            .is_ok_and(|t| now.as_second() - t.as_second() <= DAYS * 86400)
    };
    if !rec.values().any(|r| !r.shipped.is_empty()) {
        return vec![];
    }
    SIZES
        .iter()
        .map(|size| {
            let rows: Vec<&ItemCost> = rec
                .values()
                .filter(recent)
                .filter(|r| r.size == *size)
                .collect();
            SizeRow {
                size: (*size).into(),
                items: rows.len(),
                estimate: middle_text(
                    &rows
                        .iter()
                        .filter_map(|r| pct(r.estimate_units, r.estimate_pct, unit))
                        .collect::<Vec<_>>(),
                ),
                real: middle_text(
                    &rows
                        .iter()
                        .filter_map(|r| pct(r.real_units, r.real_pct, unit))
                        .collect::<Vec<_>>(),
                ),
            }
        })
        .collect()
}

fn file(tools: &Path) -> PathBuf {
    DevHome::of(tools).join("state/item-costs.json")
}

pub fn read(kept: &mut Kept, tools: &Path) -> Costs {
    kept.json(&file(tools))
        .and_then(|j| serde_json::from_value(j).ok())
        .unwrap_or_default()
}

fn save(tools: &Path, rec: &Costs) {
    super::kept::save(
        &file(tools),
        &serde_json::to_string(rec).unwrap_or_default(),
    );
}

fn name_of(answer: &str) -> String {
    Path::new(answer)
        .file_name()
        .map_or(String::new(), |n| n.to_string_lossy().into_owned())
}

fn lane_of(folder: &str) -> &str {
    if folder == "tests" {
        "testfix"
    } else {
        folder
    }
}

pub fn started_now(
    tools: &Path,
    folder: &str,
    title: &str,
    answer: &str,
    by: impl FnOnce(&str) -> (String, String),
) {
    let _ = locked(tools, || started(tools, folder, title, answer, by));
}

fn locked(tools: &Path, work: impl FnOnce()) -> Result<(), crate::error::Error> {
    crate::cmds::files::with_lock(&DevHome::of(tools).join("state/item-costs.lock"), work)
}

fn started(
    tools: &Path,
    folder: &str,
    title: &str,
    answer: &str,
    by: impl FnOnce(&str) -> (String, String),
) {
    let mut kept = Kept::default();
    let Some(item) = buildcosts::item_of(&mut kept, tools, lane_of(folder), title) else {
        return;
    };
    let mut rec = read(&mut kept, tools);
    let now = Timestamp::now();
    let answer = name_of(answer);
    if rec.contains_key(&item.id) {
        start(&mut rec, &item, &answer, None, None, now);
    } else {
        let claude = crate::cmds::files::claude_dir();
        let built = buildcosts::read(&mut kept, tools, &claude);
        let (model, effort) = by(item.size.word());
        let estimate = estimate(
            &rec,
            &built,
            item.size.word(),
            item.kind.word(),
            (&model, &effort),
        );
        let unit = week_unit(&mut kept, tools);
        start(&mut rec, &item, &answer, estimate, unit, now);
    }
    save(tools, &rec);
}

pub fn rebased_now(tools: &Path, folder: &str, title: &str, answer: &str) {
    let _ = locked(tools, || rebased(tools, folder, title, answer));
}

fn rebased(tools: &Path, folder: &str, title: &str, answer: &str) {
    let mut kept = Kept::default();
    let Some(item) = buildcosts::item_of(&mut kept, tools, lane_of(folder), title) else {
        return;
    };
    let mut rec = read(&mut kept, tools);
    if let Some(row) = rec.get_mut(&item.id) {
        push(row, &name_of(answer));
        save(tools, &rec);
    }
}

pub fn shipped_now(tools: &Path, id: &str) {
    let _ = locked(tools, || shipped(tools, id));
}

fn shipped(tools: &Path, id: &str) {
    let mut kept = Kept::default();
    let mut rec = read(&mut kept, tools);
    if !rec.contains_key(id) {
        return;
    }
    let answers = DevHome::of(tools).join("sessions");
    let claude = crate::cmds::files::claude_dir();
    let unit = week_unit(&mut kept, tools);
    let sid_of = |name: &str| {
        buildcosts::last_line(
            &std::fs::read_to_string(answers.join(format!("{name}.sid"))).unwrap_or_default(),
        )
    };
    let units = |sid: &str| buildcosts::units_of(&buildcosts::logs(&claude, sid));
    ship(&mut rec, id, Timestamp::now(), unit, &sid_of, &units);
    save(tools, &rec);
}

fn week_unit(kept: &mut Kept, tools: &Path) -> Option<f64> {
    usage::read(kept, tools, &jiff::Zoned::now())
        .week_unit
        .filter(|u| *u != 0.0)
}

#[cfg(test)]
#[path = "tests/itemcosts.rs"]
mod tests;
