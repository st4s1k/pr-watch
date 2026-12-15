use super::buildcosts::{self, Built, SessionSpan, TimeWindow};
use super::estimate::{CostUnit, Estimate};
use super::items::Item;
use super::kept::BackfillMark;
use super::quota;
use super::ship::ShipTimes;
use super::sources::{Pool, Step, Way};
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
    pub fn estimate(&self, source: Step, size: &str, kind: &str, by: (&str, &str)) -> Option<f64> {
        estimate(self.items, self.built, source, size, kind, by)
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
                    .map(|(e, u)| buildcosts::window_pct(e, u))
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
        .map(|t| buildcosts::round(t.iter().sum(), 2));
    row.real_pct = row
        .real_units
        .zip(unit)
        .map(|(r, u)| buildcosts::window_pct(r, u));
}

pub fn estimate(
    rec: &Costs,
    built: &[Built],
    source: Step,
    size: &str,
    kind: &str,
    by: (&str, &str),
) -> Option<f64> {
    let mut done: Vec<&ItemCost> = rec
        .values()
        .filter(|r| r.step() == source && !r.shipped.is_empty() && measured(r.real_units).is_some())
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
        .or_else(|| buildcosts::expected(built, source, size, kind, by));
    let Some(floor) = size_floor(&done, size) else {
        return est;
    };
    Some(est.map_or(floor, |e| e.max(floor)))
}

struct EstimateQuery<'a> {
    rec: &'a Costs,
    built: &'a [Built],
    source: Step,
    size: &'a str,
    kind: &'a str,
    by: (&'a str, &'a str),
}

fn estimate_field(
    q: &EstimateQuery<'_>,
    item_val: impl Fn(&ItemCost) -> Option<f64>,
    built_val: impl Fn(&Built) -> Option<f64>,
    places: i32,
) -> Option<f64> {
    let mut done: Vec<&ItemCost> = q
        .rec
        .values()
        .filter(|r| {
            r.step() == q.source && !r.shipped.is_empty() && measured(item_val(r)).is_some()
        })
        .collect();
    done.sort_by(|a, b| a.shipped.cmp(&b.shipped));
    let from_items = (0..3)
        .find_map(|level| {
            let xs: Vec<f64> = done
                .iter()
                .filter(|r| buildcosts::like((&r.size, &r.kind), q.size, q.kind, level))
                .filter_map(|r| item_val(r))
                .collect();
            buildcosts::middle(&xs)
        })
        .map(|m| buildcosts::round(m, places));
    if from_items.is_some() {
        return from_items;
    }
    let from_built: Vec<Built> = q
        .built
        .iter()
        .filter(|b| b.source == q.source)
        .filter_map(|b| {
            let value = built_val(b)?;
            Some(Built {
                units: value,
                ..b.clone()
            })
        })
        .collect();
    buildcosts::expected(&from_built, q.source, q.size, q.kind, q.by)
        .map(|m| buildcosts::round(m, places))
}

pub fn estimate_usd(
    rec: &Costs,
    built: &[Built],
    source: Step,
    size: &str,
    kind: &str,
    by: (&str, &str),
) -> Option<f64> {
    let q = EstimateQuery {
        rec,
        built,
        source,
        size,
        kind,
        by,
    };
    estimate_field(&q, |r| r.real_usd, |b| b.usd.filter(|u| *u > 0.0), 2)
}

pub fn estimate_quota_pct(
    rec: &Costs,
    built: &[Built],
    source: Step,
    size: &str,
    kind: &str,
    by: (&str, &str),
) -> Option<f64> {
    let q = EstimateQuery {
        rec,
        built,
        source,
        size,
        kind,
        by,
    };
    estimate_field(
        &q,
        |r| r.real_quota_pct,
        |b| b.quota_pct.filter(|p| *p >= 0.0),
        1,
    )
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

fn format_source_middle(source: Step, xs: &[f64], is_quota: bool) -> String {
    if xs.is_empty() {
        return NONE.into();
    }
    let m = ShipTimes::median(xs);
    match source {
        Step::Subscription => format!("{} %", buildcosts::round(m, 2)),
        s if s.is_api() => format!("${:.2}", buildcosts::round(m, 2)),
        _ if is_quota => format!("{} %", super::estimate::Estimate::whole_or_tenth(m)),
        _ => super::estimate::Estimate::format_tokens(m),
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
    source: Step,
    by: impl FnOnce(&str) -> (String, String),
) {
    let _ = locked(tools, || started(tools, folder, title, answer, source, by));
}

fn locked(tools: &Path, work: impl FnOnce()) -> Result<(), crate::error::Error> {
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
    let mut rec = read(&mut kept, tools);
    backfill_sources(&mut kept, tools, &mut rec);
    backfill_quota(&mut kept, tools, &mut rec);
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
                let pu = buildcosts::history_window(&history).and_then(|win| {
                    let all = buildcosts::pool_spans_in(&mut kept, &answers, source, win);
                    let weighted: Vec<quota::WeightedSpan> =
                        all.iter().map(SessionSpan::weighted).collect();
                    quota::pool_unit(&history, pool, &weighted)
                });
                est.zip(pu)
                    .map(|(e, u)| buildcosts::round(e / u, 2))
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
    let mut rec = read(&mut kept, tools);
    if let Some(row) = rec.get_mut(&item.id) {
        push(row, &name_of(answer));
        save(tools, &rec);
    }
}

pub fn shipped_now(tools: &Path, id: &str) {
    let _ = locked(tools, || shipped(tools, id));
}

fn item_spans_of(
    kept: &mut Kept,
    answers: &Path,
    sessions: &[String],
    source: Step,
) -> Vec<SessionSpan> {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for name in sessions {
        let answer = answers.join(name);
        if buildcosts::infer_source_of(kept, name, &answer) != source {
            continue;
        }
        let sid = buildcosts::last_line(
            &kept
                .read(&answers.join(format!("{name}.sid")))
                .unwrap_or_default(),
        );
        if sid.is_empty() || !seen.insert(sid) {
            continue;
        }
        if let Some((began, ended)) = buildcosts::span(&answer) {
            out.push(SessionSpan {
                name: name.clone(),
                began: began.as_second(),
                ended: ended.as_second(),
                tokens: buildcosts::read_tokens(kept, &answer),
            });
        }
    }
    out
}

fn item_quota_pct(
    history: &[quota::QuotaReading],
    all: &[SessionSpan],
    pool: Pool,
    spans: &[SessionSpan],
) -> Option<f64> {
    if history.is_empty() || spans.is_empty() {
        return None;
    }
    let mut sum = 0.0;
    let mut all_ok = true;
    for span in spans {
        let own = span.weighted();
        let mut weighted_all: Vec<quota::WeightedSpan> = all
            .iter()
            .filter(|s| s.name != span.name)
            .map(SessionSpan::weighted)
            .collect();
        weighted_all.push(own);
        if let Some(pct) = quota::share_pct(history, pool, own, &weighted_all) {
            sum += pct;
        } else {
            all_ok = false;
            break;
        }
    }
    if all_ok && (spans.len() < 2 || sum > 0.0) {
        return Some(buildcosts::round(sum, 2));
    }
    if spans.len() < 2 {
        return None;
    }
    let began = spans.iter().map(|s| s.began).min()?;
    let ended = spans.iter().map(|s| s.ended).max()?;
    let weight: f64 = spans.iter().map(|s| s.tokens).sum();
    let own = quota::WeightedSpan {
        began,
        ended,
        weight,
    };
    let mut weighted_all: Vec<quota::WeightedSpan> = all
        .iter()
        .filter(|s| !spans.iter().any(|own_s| own_s.name == s.name))
        .map(SessionSpan::weighted)
        .collect();
    weighted_all.push(own);
    quota::share_pct(history, pool, own, &weighted_all).map(|p| buildcosts::round(p, 2))
}

fn bracket_window(
    history: &[quota::QuotaReading],
    spans: &[SessionSpan],
    checked_at: Option<i64>,
) -> Option<TimeWindow> {
    if history.is_empty() || spans.is_empty() {
        return None;
    }
    let cutoff = checked_at.unwrap_or(i64::MIN);
    let mut win: Option<TimeWindow> = None;
    let mut has_new = false;
    let mut consider = |began: i64, ended: i64| {
        if let Some(b) = quota::bracket_bounds(history, began, ended) {
            let tw = TimeWindow::from_bracket(b);
            match &mut win {
                Some(w) => w.include(tw),
                None => win = Some(tw),
            }
            if b.after > cutoff {
                has_new = true;
            }
        }
    };
    for s in spans {
        consider(s.began, s.ended);
    }
    if spans.len() >= 2 {
        if let (Some(b), Some(e)) = (
            spans.iter().map(|s| s.began).min(),
            spans.iter().map(|s| s.ended).max(),
        ) {
            consider(b, e);
        }
    }
    has_new.then_some(win).flatten()
}

struct ItemBackfill {
    id: String,
    pool: Pool,
    own: Vec<SessionSpan>,
}

struct SourceItemBackfill {
    window: TimeWindow,
    items: Vec<ItemBackfill>,
}

fn collect_item_brackets(
    kept: &mut Kept,
    dirs: &MeasureDirs<'_>,
    history: &[quota::QuotaReading],
    max_hist: i64,
    rec: &mut Costs,
) -> (BTreeMap<Step, SourceItemBackfill>, bool) {
    let mut by_source: BTreeMap<Step, SourceItemBackfill> = BTreeMap::new();
    let mut changed = false;
    for (id, row) in rec.iter_mut() {
        let upgrading = row.quota_version < buildcosts::QUOTA_VERSION;
        if row.shipped.is_empty()
            || (!upgrading
                && (row.real_quota_pct.is_some()
                    || row.quota_checked_at.is_some_and(|t| t >= max_hist)))
        {
            continue;
        }
        let source = row.step();
        let Step::Agy(pool, Way::Subscription) = source else {
            continue;
        };
        if upgrading {
            let cost = measure_sessions(kept, dirs, &row.sessions, source, None);
            if cost.units.is_some() && row.real_units != cost.units {
                row.real_units = cost.units;
                changed = true;
            }
        }
        let own = item_spans_of(kept, dirs.answers, &row.sessions, source);
        let checked_at = if upgrading {
            None
        } else {
            row.quota_checked_at
        };
        let Some(win) = bracket_window(history, &own, checked_at) else {
            row.quota_checked_at = Some(max_hist);
            row.quota_version = buildcosts::QUOTA_VERSION;
            changed = true;
            continue;
        };
        let group = by_source
            .entry(source)
            .or_insert_with(|| SourceItemBackfill {
                window: win,
                items: Vec::new(),
            });
        group.window.include(win);
        group.items.push(ItemBackfill {
            id: id.clone(),
            pool,
            own,
        });
    }
    (by_source, changed)
}

fn backfill_quota(kept: &mut Kept, tools: &Path, rec: &mut Costs) -> bool {
    let needs = rec.values().any(|r| {
        !r.shipped.is_empty()
            && r.step().is_agy_signin()
            && (r.real_quota_pct.is_none() || r.quota_version < buildcosts::QUOTA_VERSION)
    });
    if !needs {
        return false;
    }
    let state = DevHome::of(tools).join("state");
    let history = quota::read_history_kept(kept, &state);
    let Some(max_hist) = history
        .iter()
        .filter(|r| !r.limits.is_empty())
        .map(|r| r.at)
        .max()
    else {
        return false;
    };
    let answers = DevHome::of(tools).join("sessions");
    let claude = crate::cmds::files::claude_dir();
    let brain = buildcosts::brain_dir();
    let dirs = MeasureDirs {
        answers: &answers,
        claude: &claude,
        brain: &brain,
    };
    let (by_source, mut changed) = collect_item_brackets(kept, &dirs, &history, max_hist, rec);
    let hist_win = buildcosts::history_window(&history);
    for (source, group) in by_source {
        let mut win = group.window;
        if let Some(hw) = hist_win {
            win.include(hw);
        }
        let all = buildcosts::pool_spans_in(kept, &answers, source, win);
        let all_weighted: Vec<quota::WeightedSpan> =
            all.iter().map(SessionSpan::weighted).collect();
        let pool_unit = match source {
            Step::Agy(pool, Way::Subscription) => quota::pool_unit(&history, pool, &all_weighted),
            _ => None,
        };
        for item in group.items {
            if let Some(row) = rec.get_mut(&item.id) {
                let real_pct = match (measured(row.real_units), pool_unit) {
                    (Some(u), Some(pu)) => Some(buildcosts::round(u / pu, 2)),
                    _ => item_quota_pct(&history, &all, item.pool, &item.own),
                };
                if let Some(pct) = real_pct {
                    row.real_quota_pct = Some(pct);
                }
                if let (Some(eu), Some(pu)) = (measured(row.estimate_units), pool_unit) {
                    row.estimate_quota_pct = Some(buildcosts::round(eu / pu, 2));
                }
                row.quota_checked_at = Some(max_hist);
                row.quota_version = buildcosts::QUOTA_VERSION;
                changed = true;
            }
        }
    }
    changed
}

struct MeasureDirs<'a> {
    answers: &'a Path,
    claude: &'a Path,
    brain: &'a Path,
}

struct MeasuredCost {
    units: Option<f64>,
    pct: Option<f64>,
    usd: Option<f64>,
}

fn infer_item_source(kept: &mut Kept, answers: &Path, sessions: &[String]) -> Option<Step> {
    sessions
        .iter()
        .find_map(|name| buildcosts::logged_source_of(kept, name, &answers.join(name)))
}

fn measure_sessions(
    kept: &mut Kept,
    dirs: &MeasureDirs<'_>,
    sessions: &[String],
    source: Step,
    unit: Option<f64>,
) -> MeasuredCost {
    let mut seen = std::collections::HashSet::new();
    let mut all_units = Vec::new();
    let mut total_usd = 0.0;
    let mut has_usd = false;
    let mut missing = false;
    for name in sessions {
        let answer = dirs.answers.join(name);
        if buildcosts::infer_source_of(kept, name, &answer) != source {
            continue;
        }
        let sid = buildcosts::last_line(
            &kept
                .read(&dirs.answers.join(format!("{name}.sid")))
                .unwrap_or_default(),
        );
        if sid.is_empty() || !seen.insert(sid) {
            continue;
        }
        let model = kept
            .read(&dirs.answers.join(format!("{name}.source")))
            .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
            .and_then(|j| j["model"].as_str().map(str::to_string))
            .unwrap_or_default();
        match buildcosts::session_cost(kept, &answer, dirs.claude, dirs.brain, source, &model) {
            Some((u, d)) => {
                all_units.push(u);
                if let Some(d) = d {
                    total_usd += d;
                    has_usd = true;
                }
            }
            None => missing = true,
        }
    }
    let units =
        (!missing && !all_units.is_empty()).then(|| buildcosts::round(all_units.iter().sum(), 2));
    let pct = units.zip(unit).map(|(r, u)| buildcosts::window_pct(r, u));
    let usd = (source.is_api() && !missing && has_usd).then(|| buildcosts::round(total_usd, 4));
    MeasuredCost { units, pct, usd }
}

fn backfill_sources(kept: &mut Kept, tools: &Path, rec: &mut Costs) -> bool {
    let needs = rec
        .values()
        .any(|r| r.source.is_empty() && !r.sessions.is_empty());
    if !needs {
        return false;
    }
    let answers = DevHome::of(tools).join("sessions");
    let claude = crate::cmds::files::claude_dir();
    let brain = buildcosts::brain_dir();
    let dirs = MeasureDirs {
        answers: &answers,
        claude: &claude,
        brain: &brain,
    };
    let mut sub_unit: Option<Option<f64>> = None;
    let mut changed = false;
    for row in rec.values_mut() {
        if !row.source.is_empty() || row.sessions.is_empty() {
            continue;
        }
        let Some(source) = infer_item_source(kept, &answers, &row.sessions) else {
            continue;
        };
        row.source = source.word().into();
        changed = true;
        if row.shipped.is_empty() {
            continue;
        }
        let missing_cost = row.real_units.is_none()
            || (source == Step::Subscription && row.real_pct.is_none())
            || (source.is_api() && row.real_usd.is_none());
        if !missing_cost {
            continue;
        }
        let unit = if source == Step::Subscription {
            *sub_unit.get_or_insert_with(|| week_unit(kept, tools))
        } else {
            None
        };
        let cost = measure_sessions(kept, &dirs, &row.sessions, source, unit);
        if row.real_units.is_none() {
            row.real_units = cost.units;
        }
        if row.real_pct.is_none() {
            row.real_pct = cost.pct;
        }
        if row.real_usd.is_none() {
            row.real_usd = cost.usd;
        }
    }
    changed
}

pub fn backfill_quota_now(kept: &mut Kept, tools: &Path, rec: &mut Costs) {
    let needs = rec.values().any(|r| {
        (r.source.is_empty() && !r.sessions.is_empty())
            || (!r.shipped.is_empty()
                && r.step().is_agy_signin()
                && (r.real_quota_pct.is_none() || r.quota_version < buildcosts::QUOTA_VERSION))
    });
    if !needs {
        return;
    }
    let state = DevHome::of(tools).join("state");
    let mark_of = || BackfillMark {
        history: super::kept::mark(&state.join(quota::HISTORY_FILE)),
        costs: super::kept::mark(&file(tools)),
    };
    let mark = mark_of();
    if kept.quota_backfill == Some(mark) {
        return;
    }
    let sources_changed = backfill_sources(kept, tools, rec);
    let quota_changed = backfill_quota(kept, tools, rec);
    if !sources_changed && !quota_changed {
        kept.quota_backfill = Some(mark);
        return;
    }
    let _ = locked(tools, || {
        let mut inner = Kept::default();
        let mut fresh = read(&mut inner, tools);
        let fresh_sources = backfill_sources(&mut inner, tools, &mut fresh);
        let fresh_quota = backfill_quota(&mut inner, tools, &mut fresh);
        if fresh_sources || fresh_quota {
            save(tools, &fresh);
        }
    });
    kept.quota_backfill = Some(mark_of());
}

fn shipped(tools: &Path, id: &str) {
    let mut kept = Kept::default();
    let mut rec = read(&mut kept, tools);
    let Some(row) = rec.get(id) else {
        return;
    };
    let sessions = row.sessions.clone();
    let answers = DevHome::of(tools).join("sessions");
    let inferred = if row.source.is_empty() {
        infer_item_source(&mut kept, &answers, &sessions)
    } else {
        None
    };
    let source = inferred.unwrap_or_else(|| row.step());
    let claude = crate::cmds::files::claude_dir();
    let brain = buildcosts::brain_dir();
    let dirs = MeasureDirs {
        answers: &answers,
        claude: &claude,
        brain: &brain,
    };
    let unit = (source == Step::Subscription)
        .then(|| week_unit(&mut kept, tools))
        .flatten();
    let cost = measure_sessions(&mut kept, &dirs, &sessions, source, unit);
    let (real_quota, max_hist) = match source {
        Step::Agy(pool, Way::Subscription) => {
            let history = quota::read_history_kept(&mut kept, &DevHome::of(tools).join("state"));
            let max_hist = history
                .iter()
                .filter(|r| !r.limits.is_empty())
                .map(|r| r.at)
                .max();
            let own = item_spans_of(&mut kept, &answers, &sessions, source);
            let win = match (
                buildcosts::history_window(&history),
                bracket_window(&history, &own, None),
            ) {
                (Some(mut hw), Some(bw)) => {
                    hw.include(bw);
                    Some(hw)
                }
                (Some(w), None) | (None, Some(w)) => Some(w),
                (None, None) => None,
            };
            let pct = win.and_then(|win| {
                let all = buildcosts::pool_spans_in(&mut kept, &answers, source, win);
                let all_weighted: Vec<quota::WeightedSpan> =
                    all.iter().map(SessionSpan::weighted).collect();
                let pu = quota::pool_unit(&history, pool, &all_weighted);
                match (measured(cost.units), pu) {
                    (Some(u), Some(pu)) => Some(buildcosts::round(u / pu, 2)),
                    _ => item_quota_pct(&history, &all, pool, &own),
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

fn week_unit(kept: &mut Kept, tools: &Path) -> Option<f64> {
    usage::read(kept, tools, &jiff::Zoned::now())
        .week_unit
        .filter(|u| *u != 0.0)
}

#[cfg(test)]
#[path = "tests/itemcosts.rs"]
mod tests;
