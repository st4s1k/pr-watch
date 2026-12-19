use super::buildcosts::Built;
use super::building::Building;
use super::itemcosts::{Costs, ItemCost};
use super::items::{Kind, Size};
use super::prices::Prices;
use super::queue::QueueRow;
use super::sessions::Cost;
use super::settings::{BySizes, LaneSet, Settings};
use super::ship::ShipTimes;
use super::sources::{Pool, Step, Way};
use jiff::Timestamp;
use serde::{Deserialize, Serialize};

const LAST: usize = 10;
const MIN_SHIPPED: usize = 5;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum CostUnit {
    #[default]
    ClaudeWeekPct,
    Dollars,
    QuotaPct,
    Tokens,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Estimate {
    pub source: Step,
    pub unit: CostUnit,
    pub value: Option<f64>,
    #[serde(default)]
    pub has_fallback: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct SourceTotal {
    pub source: Step,
    pub value: String,
    pub what: String,
}

pub struct PriceOn<'a> {
    pub built: &'a [Built],
    pub items: &'a Costs,
    pub usual: Option<f64>,
    pub unit: Option<f64>,
    pub building: Option<&'a Building>,
    pub settings: Option<&'a Settings>,
    pub lane_key: &'a str,
    pub now: Timestamp,
    pub log: &'a [String],
}

pub struct RowEstimate {
    pub cost: Option<f64>,
    pub window_pct: Option<f64>,
    pub estimate: Estimate,
}

struct EstimateQuery<'a> {
    rec: &'a Costs,
    built: &'a [Built],
    source: Step,
    size: &'a str,
    kind: &'a str,
    by: (&'a str, &'a str),
}

impl Estimate {
    pub const SMALL_PCT: f64 = 0.1;

    pub fn unit_of(step: Step, has_quota_pct: bool) -> CostUnit {
        match step {
            Step::Subscription => CostUnit::ClaudeWeekPct,
            Step::Api | Step::Agy(_, Way::Api) => CostUnit::Dollars,
            Step::Agy(_, Way::Subscription) if has_quota_pct => CostUnit::QuotaPct,
            Step::Agy(_, Way::Subscription) => CostUnit::Tokens,
        }
    }

    pub fn whole_or_tenth(value: f64) -> String {
        let rounded = Prices::round(value, 1);
        if (rounded - rounded.round()).abs() < 1e-9 {
            format!("{:.0}", rounded.round())
        } else {
            format!("{rounded:.1}")
        }
    }

    pub fn format_tokens(millions: f64) -> String {
        let tokens = millions * 1_000_000.0;
        if tokens < 1000.0 {
            format!("{:.0} tokens", tokens.round())
        } else if tokens < 1_000_000.0 {
            format!("{:.0}k tokens", (tokens / 1000.0).round())
        } else {
            format!("{:.1}M tokens", tokens / 1_000_000.0)
        }
    }

    pub fn family_name(step: Step) -> &'static str {
        match step {
            Step::Agy(Pool::Claude, _) => "Claude",
            _ => "Gemini",
        }
    }

    pub fn format_value(unit: CostUnit, value: f64, is_estimate: bool) -> String {
        let tilde = if is_estimate { "~" } else { "" };
        match unit {
            CostUnit::ClaudeWeekPct => {
                if value < Self::SMALL_PCT {
                    "<0.1 %".to_string()
                } else {
                    format!("{tilde}{value:.1} %")
                }
            }
            CostUnit::Dollars => format!("{tilde}${value:.2}"),
            CostUnit::QuotaPct => {
                if value < Self::SMALL_PCT {
                    "<0.1 %".to_string()
                } else {
                    format!("{tilde}{} %", Self::whole_or_tenth(value))
                }
            }
            CostUnit::Tokens => format!("{tilde}{}", Self::format_tokens(value)),
        }
    }

    pub fn table_text(&self) -> Option<String> {
        self.value.map(|v| Self::format_value(self.unit, v, true))
    }

    pub fn real_text(&self) -> Option<String> {
        self.value.map(|v| Self::format_value(self.unit, v, false))
    }

    pub fn week_share(pct: f64) -> String {
        if pct < Self::SMALL_PCT {
            "under 0.1 %".to_string()
        } else {
            format!("about {pct:.1} %")
        }
    }

    pub fn short(&self) -> String {
        let Some(v) = self.value else {
            return format!("no estimate on {} yet", self.source.short_name());
        };
        match self.unit {
            CostUnit::ClaudeWeekPct => {
                if v < Self::SMALL_PCT {
                    "under 0.1 % Claude week".to_string()
                } else {
                    format!("~{v:.1} % Claude week")
                }
            }
            CostUnit::Dollars => format!("~${v:.2}"),
            CostUnit::QuotaPct => {
                format!(
                    "~{} % {} quota",
                    Self::whole_or_tenth(v),
                    Self::family_name(self.source)
                )
            }
            CostUnit::Tokens => {
                format!(
                    "~{} on {}",
                    Self::format_tokens(v),
                    self.source.short_name()
                )
            }
        }
    }

    pub fn hover(&self) -> Option<String> {
        self.has_fallback.then(|| {
            format!(
                "Estimate for {}. If it rests when the build starts, a later source runs it and this number is for another source.",
                self.source.short_name()
            )
        })
    }

    pub(super) fn like(of: (&str, &str), size: &str, kind: &str, level: usize) -> bool {
        match level {
            0 => !size.is_empty() && of.0 == size && of.1 == kind,
            1 => !size.is_empty() && of.0 == size,
            _ => true,
        }
    }

    pub(super) fn middle(xs: &[f64]) -> Option<f64> {
        let last = &xs[xs.len().saturating_sub(LAST)..];
        (!last.is_empty()).then(|| ShipTimes::median(last))
    }

    pub fn expected(
        builds: &[Built],
        source: Step,
        size: &str,
        kind: &str,
        by: (&str, &str),
    ) -> Option<f64> {
        let builds: Vec<&Built> = builds.iter().filter(|b| b.source == source).collect();
        if builds.is_empty() {
            return None;
        }
        let (model, effort) = by;
        let same = |b: &&Built| !model.is_empty() && b.model == model;
        let exact = |b: &&Built| same(b) && b.effort == effort;
        let units = |level, of: &dyn Fn(&&Built) -> bool| {
            let xs: Vec<f64> = builds
                .iter()
                .filter(|b| Self::like((&b.size, &b.kind), size, kind, level) && of(b))
                .map(|b| b.units)
                .collect();
            Self::middle(&xs)
        };
        let others = |level| {
            let xs: Vec<f64> = builds
                .iter()
                .filter(|b| Self::like((&b.size, &b.kind), size, kind, level) && !same(b))
                .map(|b| b.units * Prices::ratio(model, &b.model))
                .collect();
            Self::middle(&xs)
        };
        units(0, &exact)
            .or_else(|| units(1, &exact))
            .or_else(|| units(0, &same))
            .or_else(|| units(1, &same))
            .or_else(|| others(0))
            .or_else(|| others(1))
            .or_else(|| units(2, &same))
            .or_else(|| others(2))
            .map(|m| Prices::round(m, 2))
    }

    pub fn minutes_of(builds: &[Built], size: &str, kind: &str) -> Option<f64> {
        let timed = |level| {
            let xs: Vec<f64> = builds
                .iter()
                .filter(|b| Self::like((&b.size, &b.kind), size, kind, level))
                .filter_map(|b| b.minutes)
                .collect();
            Self::middle(&xs)
        };
        (0..2).find_map(timed).map(|m| Prices::round(m, 0))
    }

    pub fn estimate_for(
        on: &PriceOn,
        resolved: &super::settings::ResolvedBuild,
        size: &str,
        kind: &str,
    ) -> RowEstimate {
        let by = (resolved.model.as_str(), resolved.effort.as_str());
        match resolved.step {
            Step::Subscription => {
                let cloud_units = resolved
                    .cloud
                    .then(|| {
                        super::cloudcompare::Compare::estimate(
                            on.log,
                            &format!("{} · {}", by.0, by.1),
                        )
                    })
                    .flatten();
                let units = cloud_units.or_else(|| {
                    Self::item_units(on.items, on.built, resolved.step, size, kind, by)
                });
                let pct = units
                    .zip(on.unit)
                    .map(|(cost, unit)| Prices::window_pct(cost, unit));
                RowEstimate {
                    cost: units,
                    window_pct: pct,
                    estimate: Self {
                        source: resolved.step,
                        unit: CostUnit::ClaudeWeekPct,
                        value: pct,
                        has_fallback: resolved.has_fallback,
                    },
                }
            }
            s if s.is_api() => {
                let usd = Self::item_usd(on.items, on.built, s, size, kind, by);
                RowEstimate {
                    cost: None,
                    window_pct: None,
                    estimate: Self {
                        source: s,
                        unit: CostUnit::Dollars,
                        value: usd,
                        has_fallback: resolved.has_fallback,
                    },
                }
            }
            _ => {
                let pct = Self::item_quota_pct(on.items, on.built, resolved.step, size, kind, by);
                let estimate = if pct.is_some() {
                    Self {
                        source: resolved.step,
                        unit: CostUnit::QuotaPct,
                        value: pct,
                        has_fallback: resolved.has_fallback,
                    }
                } else {
                    let tokens =
                        Self::item_units(on.items, on.built, resolved.step, size, kind, by);
                    Self {
                        source: resolved.step,
                        unit: CostUnit::Tokens,
                        value: tokens,
                        has_fallback: resolved.has_fallback,
                    }
                };
                RowEstimate {
                    cost: None,
                    window_pct: None,
                    estimate,
                }
            }
        }
    }

    fn set_time_and_building(row: &mut QueueRow, on: &PriceOn) {
        let size = row.size.map_or("", Size::word);
        let kind = row.kind.as_ref().map_or("", Kind::word);
        row.minutes = Self::minutes_of(on.built, size, kind)
            .or(on.usual)
            .filter(|m| *m != 0.0);
        if let (true, Some(b)) = (row.building, on.building) {
            row.spent = match b.cost {
                Ok(Cost::Units(u)) => Some(u),
                _ => None,
            };
            row.ran = Some(b.ran);
        }
    }

    pub fn price_on(rows: &mut [QueueRow], on: &PriceOn) {
        for row in rows.iter_mut() {
            let (size, kind) = (
                row.size.map_or("", Size::word),
                row.kind.as_ref().map_or("", Kind::word),
            );
            if let Some(s) = on.settings {
                match s.build_step(on.lane_key, row.size, on.now) {
                    Ok(resolved) => {
                        let priced = Self::estimate_for(on, &resolved, size, kind);
                        row.source = Some(resolved.step);
                        row.model = Some(resolved.model);
                        row.effort = Some(resolved.effort);
                        row.cost = priced.cost;
                        row.window_pct = priced.window_pct;
                        row.estimate = Some(priced.estimate);
                        row.unknown_why = None;
                    }
                    Err(why) => {
                        row.source = None;
                        row.model = None;
                        row.effort = None;
                        row.cost = None;
                        row.window_pct = None;
                        row.estimate = None;
                        row.unknown_why = Some(why.to_string());
                    }
                }
            } else {
                row.source = None;
                row.model = None;
                row.effort = None;
                row.estimate = None;
                row.unknown_why = Some(if row.size.is_none() {
                    "No size on this item.".to_string()
                } else {
                    "Settings were not read.".to_string()
                });
                if row.size.is_some() {
                    let by = LaneSet::default().resolved(
                        &BySizes::default(),
                        Step::Subscription.word(),
                        "build",
                        size,
                    );
                    let units = Self::item_units(
                        on.items,
                        on.built,
                        Step::Subscription,
                        size,
                        kind,
                        (&by.0, &by.1),
                    );
                    row.cost = units;
                    row.window_pct = units
                        .zip(on.unit)
                        .map(|(cost, unit)| Prices::window_pct(cost, unit));
                } else {
                    row.cost = None;
                    row.window_pct = None;
                }
            }
            Self::set_time_and_building(row, on);
        }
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
        let on = PriceOn {
            built,
            items,
            usual,
            unit,
            building,
            settings: None,
            lane_key: "",
            now: Timestamp::now(),
            log: &[],
        };
        for row in rows.iter_mut() {
            let (size, kind) = (
                row.size.map_or("", Size::word),
                row.kind.as_ref().map_or("", Kind::word),
            );
            let by = set
                .0
                .resolved(set.1, Step::Subscription.word(), "build", size);
            let units = Self::item_units(
                on.items,
                on.built,
                Step::Subscription,
                size,
                kind,
                (&by.0, &by.1),
            );
            row.cost = units;
            row.window_pct = units
                .zip(on.unit)
                .map(|(cost, unit)| Prices::window_pct(cost, unit));
            row.estimate = row.window_pct.map(|pct| Self {
                source: Step::Subscription,
                unit: CostUnit::ClaudeWeekPct,
                value: Some(pct),
                has_fallback: false,
            });
            Self::set_time_and_building(row, &on);
        }
    }

    pub fn item_units(
        rec: &Costs,
        built: &[Built],
        source: Step,
        size: &str,
        kind: &str,
        by: (&str, &str),
    ) -> Option<f64> {
        let mut done: Vec<&ItemCost> = rec
            .values()
            .filter(|r| {
                r.step() == source
                    && !r.shipped.is_empty()
                    && Self::measured(r.real_units).is_some()
            })
            .collect();
        done.sort_by(|a, b| a.shipped.cmp(&b.shipped));
        let est = (0..3)
            .find_map(|level| {
                let xs: Vec<f64> = done
                    .iter()
                    .filter(|r| Self::like((&r.size, &r.kind), size, kind, level))
                    .filter_map(|r| r.real_units)
                    .collect();
                Self::middle(&xs)
            })
            .map(|m| Prices::round(m, 2))
            .or_else(|| Self::expected(built, source, size, kind, by));
        let Some(floor) = Self::size_floor(&done, size) else {
            return est;
        };
        Some(est.map_or(floor, |e| e.max(floor)))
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
                r.step() == q.source
                    && !r.shipped.is_empty()
                    && Self::measured(item_val(r)).is_some()
            })
            .collect();
        done.sort_by(|a, b| a.shipped.cmp(&b.shipped));
        let from_items = (0..3)
            .find_map(|level| {
                let xs: Vec<f64> = done
                    .iter()
                    .filter(|r| Self::like((&r.size, &r.kind), q.size, q.kind, level))
                    .filter_map(|r| item_val(r))
                    .collect();
                Self::middle(&xs)
            })
            .map(|m| Prices::round(m, places));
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
        Self::expected(&from_built, q.source, q.size, q.kind, q.by)
            .map(|m| Prices::round(m, places))
    }

    pub fn item_usd(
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
        Self::estimate_field(&q, |r| r.real_usd, |b| b.usd.filter(|u| *u > 0.0), 2)
    }

    pub fn item_quota_pct(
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
        Self::estimate_field(
            &q,
            |r| r.real_quota_pct,
            |b| b.quota_pct.filter(|p| *p >= 0.0),
            1,
        )
    }

    fn size_floor(done: &[&ItemCost], size: &str) -> Option<f64> {
        if size.is_empty() {
            return None;
        }
        let of_size: Vec<f64> = done
            .iter()
            .filter(|r| Self::like((&r.size, &r.kind), size, "", 1))
            .filter_map(|r| r.real_units)
            .collect();
        if of_size.len() >= MIN_SHIPPED {
            return None;
        }
        Self::middle(&of_size).map(|m| Prices::round(m, 2))
    }

    pub(super) fn measured(x: Option<f64>) -> Option<f64> {
        x.filter(|u| *u > 0.0)
    }

    pub fn error_pct(estimate: Option<f64>, real: Option<f64>) -> Option<f64> {
        let (est, real) = (Self::measured(estimate)?, Self::measured(real)?);
        Some((real - est) / est * 100.0)
    }
}

#[cfg(test)]
#[path = "tests/estimate.rs"]
mod tests;
