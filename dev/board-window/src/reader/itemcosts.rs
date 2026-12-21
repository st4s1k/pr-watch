use super::buildcosts::{self, Built, SessionSpan};
use super::estimate::{CostUnit, Estimate};
use super::items::Item;
use super::prices::Prices;
use super::quota;
use super::quotabackfill::QuotaBackfill;
use super::sessionlog::{MeasureDirs, SessionLog};
use super::ship::ShipTimes;
#[cfg(test)]
use super::sources::Pool;
use super::sources::{Step, Way};
use super::usage;
use super::Kept;
use crate::cmds::devhome::DevHome;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const SIZES: [&str; 4] = ["S", "M", "L", "XL"];
const DAYS: i64 = 14;
const NONE: &str = "–";
const SHOWN: usize = 30;
const RECENT: usize = 10;

pub type Costs = BTreeMap<String, ItemCost>;

pub struct Spent<'a> {
    pub built: &'a [Built],
    pub items: &'a Costs,
}

impl Spent<'_> {
    pub fn estimate(&self, source: Step, size: &str, kind: &str, by: (&str, &str)) -> Option<f64> {
        Estimate::item_units(self.items, self.built, source, size, kind, by)
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct ItemCost {
    pub source: String,
    pub size: String,
    pub kind: String,
    pub lane: String,
    pub started: String,
    pub shipped: String,
    pub estimate_units: Option<f64>,
    pub estimate_pct: Option<f64>,
    pub estimate_usd: Option<f64>,
    pub estimate_quota_pct: Option<f64>,
    pub real_units: Option<f64>,
    pub real_pct: Option<f64>,
    pub real_usd: Option<f64>,
    pub real_quota_pct: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quota_checked_at: Option<i64>,
    #[serde(default)]
    pub quota_version: u8,
    pub sessions: Vec<String>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl ItemCost {
    pub fn step(&self) -> Step {
        if self.source.is_empty() {
            Step::Subscription
        } else {
            Step::parse(&self.source).unwrap_or(Step::Subscription)
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct SizeRow {
    #[serde(default)]
    pub source: String,
    pub size: String,
    pub items: usize,
    pub estimate: String,
    pub real: String,
}

pub struct StartCost {
    pub units: Option<f64>,
    pub unit: Option<f64>,
    pub usd: Option<f64>,
    pub quota_pct: Option<f64>,
}

pub fn start(
    rec: &mut Costs,
    item: &Item,
    answer: &str,
    estimate: Option<f64>,
    unit: Option<f64>,
    now: Timestamp,
) {
    start_on(
        rec,
        Step::Subscription,
        item,
        answer,
        &StartCost {
            units: estimate,
            unit,
            usd: None,
            quota_pct: None,
        },
        now,
    );
}

pub fn start_on(
    rec: &mut Costs,
    source: Step,
    item: &Item,
    answer: &str,
    cost: &StartCost,
    now: Timestamp,
) {
    let row = rec.entry(item.id.clone()).or_insert_with(|| ItemCost {
        source: source.word().into(),
        size: item.size.word().into(),
        kind: item.kind.word().into(),
        lane: item.lane.clone(),
        started: now.to_string(),
        estimate_units: cost.units,
        estimate_pct: (source == Step::Subscription)
            .then(|| {
                cost.units
                    .zip(cost.unit)
                    .map(|(e, u)| Prices::window_pct(e, u))
            })
            .flatten(),
        estimate_usd: cost.usd,
        estimate_quota_pct: cost.quota_pct,
        ..ItemCost::default()
    });
    if row.source.is_empty() {
        row.source = source.word().into();
    }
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
        .map(|t| Prices::round(t.iter().sum(), 2));
    row.real_pct = row
        .real_units
        .zip(unit)
        .map(|(r, u)| Prices::window_pct(r, u));
}

pub fn estimate(
    rec: &Costs,
    built: &[Built],
    source: Step,
    size: &str,
    kind: &str,
    by: (&str, &str),
) -> Option<f64> {
    Estimate::item_units(rec, built, source, size, kind, by)
}

pub fn estimate_usd(
    rec: &Costs,
    built: &[Built],
    source: Step,
    size: &str,
    kind: &str,
    by: (&str, &str),
) -> Option<f64> {
    Estimate::item_usd(rec, built, source, size, kind, by)
}

pub fn estimate_quota_pct(
    rec: &Costs,
    built: &[Built],
    source: Step,
    size: &str,
    kind: &str,
    by: (&str, &str),
) -> Option<f64> {
    Estimate::item_quota_pct(rec, built, source, size, kind, by)
}

fn measured(x: Option<f64>) -> Option<f64> {
    x.filter(|u| *u > 0.0)
}

pub fn error_pct(estimate: Option<f64>, real: Option<f64>) -> Option<f64> {
    Estimate::error_pct(estimate, real)
}

fn pct(units: Option<f64>, stored: Option<f64>, unit: Option<f64>) -> Option<f64> {
    match unit.filter(|u| *u > 0.0) {
        Some(u) => measured(units).map(|x| Prices::round(x / u, 2)),
        None => measured(stored),
    }
}

fn format_source_middle(source: Step, xs: &[f64], is_quota: bool) -> String {
    if xs.is_empty() {
        return NONE.into();
    }
    let m = ShipTimes::median(xs);
    match source {
        Step::Subscription => format!("{} %", Prices::round(m, 2)),
        s if s.is_api() => format!("${:.2}", Prices::round(m, 2)),
        _ if is_quota => format!("{} %", Estimate::whole_or_tenth(m)),
        _ => Estimate::format_tokens(m),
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
    #[serde(default)]
    pub unit: CostUnit,
    pub rows: Vec<ChartRow>,
    pub median: Option<f64>,
    pub last10: Option<f64>,
}

impl History {
    pub fn empty(unit: CostUnit) -> Self {
        Self {
            unit,
            ..Self::default()
        }
    }
}

struct RowValues {
    estimate: Option<f64>,
    real: Option<f64>,
}

fn row_values(r: &ItemCost, cost_unit: CostUnit, week_unit: Option<f64>) -> RowValues {
    match cost_unit {
        CostUnit::ClaudeWeekPct => RowValues {
            estimate: pct(r.estimate_units, r.estimate_pct, week_unit),
            real: pct(r.real_units, r.real_pct, week_unit),
        },
        CostUnit::Dollars => RowValues {
            estimate: measured(r.estimate_usd),
            real: measured(r.real_usd),
        },
        CostUnit::QuotaPct => RowValues {
            estimate: measured(r.estimate_quota_pct),
            real: measured(r.real_quota_pct),
        },
        CostUnit::Tokens => RowValues {
            estimate: measured(r.estimate_units),
            real: measured(r.real_units),
        },
    }
}

fn middle_of(rows: &[ChartRow]) -> Option<f64> {
    let xs: Vec<f64> = rows.iter().filter_map(|r| r.error).collect();
    (!xs.is_empty()).then(|| ShipTimes::median(&xs))
}

pub fn history_for(rec: &Costs, source: Step, unit: Option<f64>) -> History {
    let mut done: Vec<(&String, &ItemCost)> = rec
        .iter()
        .filter(|(_, r)| !r.shipped.is_empty() && r.step() == source)
        .collect();
    done.sort_by(|a, b| a.1.shipped.cmp(&b.1.shipped));
    let shown = &done[done.len().saturating_sub(SHOWN)..];
    let has_quota = source.is_agy_signin()
        && shown.iter().any(|(_, r)| {
            measured(r.real_quota_pct).is_some() || measured(r.estimate_quota_pct).is_some()
        });
    let cost_unit = Estimate::unit_of(source, has_quota);
    let rows: Vec<ChartRow> = shown
        .iter()
        .map(|(id, r)| {
            let values = row_values(r, cost_unit, unit);
            let error = match cost_unit {
                CostUnit::ClaudeWeekPct => error_pct(r.estimate_units, r.real_units),
                _ => error_pct(values.estimate, values.real),
            };
            ChartRow {
                id: (*id).clone(),
                size: r.size.clone(),
                shipped: r.shipped.clone(),
                estimate: values.estimate,
                real: values.real,
                error,
            }
        })
        .collect();
    History {
        unit: cost_unit,
        median: middle_of(&rows),
        last10: middle_of(&rows[rows.len().saturating_sub(RECENT)..]),
        rows,
    }
}

pub fn histories(rec: &Costs, unit: Option<f64>) -> BTreeMap<String, History> {
    Step::ALL
        .into_iter()
        .filter_map(|step| {
            let h = history_for(rec, step, unit);
            (!h.rows.is_empty()).then(|| (step.short_name().to_string(), h))
        })
        .collect()
}

pub fn history(rec: &Costs, unit: Option<f64>) -> History {
    history_for(rec, Step::Subscription, unit)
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
    let mut sources: Vec<Step> = Step::ALL
        .into_iter()
        .filter(|step| {
            rec.values()
                .any(|r| !r.shipped.is_empty() && r.step() == *step)
        })
        .collect();
    if sources.is_empty() {
        sources.push(Step::Subscription);
    }
    let mut out = Vec::new();
    for source in sources {
        let has_quota = source.is_agy_signin()
            && rec.values().any(|r| {
                r.step() == source
                    && recent(&r)
                    && (measured(r.real_quota_pct).is_some()
                        || measured(r.estimate_quota_pct).is_some())
            });
        let cost_unit = Estimate::unit_of(source, has_quota);
        for size in SIZES {
            let rows: Vec<&ItemCost> = rec
                .values()
                .filter(recent)
                .filter(|r| r.step() == source && r.size == size)
                .collect();
            let values: Vec<RowValues> = rows
                .iter()
                .map(|r| row_values(r, cost_unit, unit))
                .collect();
            let est_vals: Vec<f64> = values.iter().filter_map(|v| v.estimate).collect();
            let real_vals: Vec<f64> = values.iter().filter_map(|v| v.real).collect();
            out.push(SizeRow {
                source: source.short_name().into(),
                size: size.into(),
                items: rows.len(),
                estimate: format_source_middle(source, &est_vals, has_quota),
                real: format_source_middle(source, &real_vals, has_quota),
            });
        }
    }
    out
}

pub(super) fn file(tools: &Path) -> PathBuf {
    DevHome::of(tools).join("state/item-costs.json")
}

pub fn read(kept: &mut Kept, tools: &Path) -> Arc<Costs> {
    kept.parsed(&file(tools)).unwrap_or_default()
}

/// The costs to change and save: read through a `Kept` of their own, dropped first, so the
/// value comes out without a copy.
pub fn owned(tools: &Path) -> Costs {
    let mut own = Kept::default();
    let rec = read(&mut own, tools);
    drop(own);
    Arc::unwrap_or_clone(rec)
}

pub(super) fn save(tools: &Path, rec: &Costs) {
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
    source: Step,
    by: impl FnOnce(&str) -> (String, String),
) {
    let _ = locked(tools, || started(tools, folder, title, answer, source, by));
}

pub(super) fn locked(tools: &Path, work: impl FnOnce()) -> Result<(), crate::error::Error> {
    crate::cmds::files::with_lock(&DevHome::of(tools).join("state/item-costs.lock"), work)
}

fn started(
    tools: &Path,
    folder: &str,
    title: &str,
    answer: &str,
    source: Step,
    by: impl FnOnce(&str) -> (String, String),
) {
    let mut kept = Kept::default();
    let Some(item) = buildcosts::item_of(&mut kept, tools, lane_of(folder), title) else {
        return;
    };
    let mut rec = owned(tools);
    QuotaBackfill::backfill_sources(&mut kept, tools, &mut rec);
    QuotaBackfill::backfill_quota(&mut kept, tools, &mut rec);
    let now = Timestamp::now();
    let answer = name_of(answer);
    if rec.contains_key(&item.id) {
        start_on(
            &mut rec,
            source,
            &item,
            &answer,
            &StartCost {
                units: None,
                unit: None,
                usd: None,
                quota_pct: None,
            },
            now,
        );
    } else {
        let claude = crate::cmds::files::claude_dir();
        let built = buildcosts::read(&mut kept, tools, &claude);
        let (model, effort) = by(item.size.word());
        let est = estimate(
            &rec,
            &built,
            source,
            item.size.word(),
            item.kind.word(),
            (&model, &effort),
        );
        let est_usd = source
            .is_api()
            .then(|| {
                estimate_usd(
                    &rec,
                    &built,
                    source,
                    item.size.word(),
                    item.kind.word(),
                    (&model, &effort),
                )
            })
            .flatten();
        let est_quota = match source {
            Step::Agy(pool, Way::Subscription) => {
                let state = DevHome::of(tools).join("state");
                let answers = DevHome::of(tools).join("sessions");
                let history = quota::read_history_kept(&mut kept, &state);
                let pu = SessionLog::history_window(&history).and_then(|win| {
                    let all = SessionLog::pool_spans_in(&mut kept, &answers, source, win);
                    let weighted: Vec<quota::WeightedSpan> =
                        all.iter().map(SessionSpan::weighted).collect();
                    quota::pool_unit(&history, pool, &weighted)
                });
                est.zip(pu)
                    .map(|(e, u)| Prices::round(e / u, 2))
                    .or_else(|| {
                        estimate_quota_pct(
                            &rec,
                            &built,
                            source,
                            item.size.word(),
                            item.kind.word(),
                            (&model, &effort),
                        )
                    })
            }
            _ => None,
        };
        let unit = (source == Step::Subscription)
            .then(|| week_unit(&mut kept, tools))
            .flatten();
        start_on(
            &mut rec,
            source,
            &item,
            &answer,
            &StartCost {
                units: est,
                unit,
                usd: est_usd,
                quota_pct: est_quota,
            },
            now,
        );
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
    let mut rec = owned(tools);
    if let Some(row) = rec.get_mut(&item.id) {
        push(row, &name_of(answer));
        save(tools, &rec);
    }
}

pub fn shipped_now(tools: &Path, id: &str) {
    let _ = locked(tools, || shipped(tools, id));
}

pub fn backfill_quota_now(kept: &mut Kept, tools: &Path, rec: &mut Arc<Costs>) {
    QuotaBackfill::backfill_quota_now(kept, tools, rec);
}

fn shipped(tools: &Path, id: &str) {
    let mut kept = Kept::default();
    let mut rec = owned(tools);
    let Some(row) = rec.get(id) else {
        return;
    };
    let sessions = row.sessions.clone();
    let answers = DevHome::of(tools).join("sessions");
    let inferred = if row.source.is_empty() {
        SessionLog::infer_item_source(&mut kept, &answers, &sessions)
    } else {
        None
    };
    let source = inferred.unwrap_or_else(|| row.step());
    let claude = crate::cmds::files::claude_dir();
    let brain = SessionLog::brain_dir();
    let dirs = MeasureDirs {
        answers: &answers,
        claude: &claude,
        brain: &brain,
    };
    let unit = (source == Step::Subscription)
        .then(|| week_unit(&mut kept, tools))
        .flatten();
    let cost = SessionLog::measure_sessions(&mut kept, &dirs, &sessions, source, unit);
    let (real_quota, max_hist) = match source {
        Step::Agy(pool, Way::Subscription) => {
            let history = quota::read_history_kept(&mut kept, &DevHome::of(tools).join("state"));
            let max_hist = history
                .iter()
                .filter(|r| !r.limits.is_empty())
                .map(|r| r.at)
                .max();
            let own = QuotaBackfill::item_spans_of(&mut kept, &answers, &sessions, source);
            let win = match (
                SessionLog::history_window(&history),
                QuotaBackfill::bracket_window(&history, &own, None),
            ) {
                (Some(mut hw), Some(bw)) => {
                    hw.include(bw);
                    Some(hw)
                }
                (Some(w), None) | (None, Some(w)) => Some(w),
                (None, None) => None,
            };
            let pct = win.and_then(|win| {
                let all = SessionLog::pool_spans_in(&mut kept, &answers, source, win);
                let all_weighted: Vec<quota::WeightedSpan> =
                    all.iter().map(SessionSpan::weighted).collect();
                let pu = quota::pool_unit(&history, pool, &all_weighted);
                match (measured(cost.units), pu) {
                    (Some(u), Some(pu)) => Some(Prices::round(u / pu, 2)),
                    _ => QuotaBackfill::item_quota_pct(&history, &all, pool, &own),
                }
            });
            (pct, max_hist)
        }
        _ => (None, None),
    };
    if let Some(row) = rec.get_mut(id) {
        if let Some(step) = inferred {
            row.source = step.word().into();
        }
        row.shipped = Timestamp::now().to_string();
        row.real_units = cost.units;
        row.real_pct = cost.pct;
        row.real_usd = cost.usd;
        row.real_quota_pct = real_quota;
        if let Some(at) = max_hist {
            row.quota_checked_at = Some(at);
        }
        if source.is_agy_signin() {
            row.quota_version = buildcosts::QUOTA_VERSION;
        }
    }
    save(tools, &rec);
}

pub(super) fn week_unit(kept: &mut Kept, tools: &Path) -> Option<f64> {
    usage::read(kept, tools, &jiff::Zoned::now())
        .week_unit
        .filter(|u| *u != 0.0)
}

#[cfg(test)]
#[path = "tests/itemcosts.rs"]
mod tests;
