use num_traits::ToPrimitive;
use prw_core::cli::provider::Provider;
use prw_core::cli::providers::Providers;
use prw_core::cli::Cli;
use prw_core::config::Settings;
use prw_store::store::Db;
use prw_types::failure::Failure;
use prw_types::statedir::StateDir;
use prw_types::usagelimits::UsageChoices;
use prw_types::whole::Whole;
use serde_json::{json, Value};

use crate::agy::{AgyAnswer, AgyPoolReading, SourceId};
pub use crate::agy::{AgyUsage, RealAgyUsage};
use crate::chart;
use crate::held::Held;
use crate::hold;
use crate::limits::{self, Limits, Mode};
use crate::reading::{Current, Reading};
use crate::series::Series;
use crate::share::{Pass, Passes, Span};
use crate::sourcechart::{SourceInput, SourceView};
use crate::words::{UsageWords, SPEND};

fn number(value: f64) -> Value {
    if value.fract() == 0.0 && value.abs() < 1e12 {
        json!(Whole::of(value))
    } else {
        json!(value)
    }
}

fn set(value: Option<f64>) -> Value {
    value.map_or(Value::Null, number)
}

pub struct Answer<'a> {
    conn: &'a mut Db,
    state_dir: &'a StateDir,
    link: &'a dyn Provider,
    agy: &'a dyn AgyUsage,
    now: i64,
    passes: Passes,
    agy_units: f64,
}

impl<'a> Answer<'a> {
    pub fn new(
        conn: &'a mut Db,
        state_dir: &'a StateDir,
        link: &'a dyn Provider,
        agy: &'a dyn AgyUsage,
        now: i64,
        passes: &[Pass],
    ) -> Answer<'a> {
        Answer {
            conn,
            state_dir,
            link,
            agy,
            now,
            passes: Passes::of(passes),
            agy_units: Passes::agy_units_since(passes, now - Span::Week.length()),
        }
    }

    fn view(limits: &Limits, line: Option<f64>) -> Value {
        let gap = limits.week.map_or_else(
            || limits.positive_gap(),
            |budget| Some(limits.gap_for(budget)),
        );
        let resume = line
            .zip(gap)
            .map(|(line, gap)| ((line - gap).max(0.0) * 10.0).round() / 10.0);
        json!({
            "week": set(limits.week), "window": set(limits.window), "stop_week": set(limits.stop_week),
            "stop_window": set(limits.stop_window), "resume": limits.resume, "gap": set(gap), "resumeAt": set(resume),
            "mode": limits.mode.key(), "follow_line": limits.follow_line, "points": number(limits.points),
            "keep_day": number(limits.keep_day), "pause_start": number(limits.pause_start),
            "corner": number(limits.corner), "spend": number(limits.spend),
            "spend_at": limits.spend_at, "spend_end": limits.spend_end,
            "modes": Mode::ALL.iter().map(|m| json!({"key": m.key(), "label": m.label()})).collect::<Vec<_>>(),
            "shares": UsageChoices::SHARES, "stops": UsageChoices::STOPS,
            "gaps": UsageChoices::SHARES.iter().map(|budget| (budget.to_string(), number(limits::default_gap(budget.to_f64().unwrap_or_default())))).collect::<serde_json::Map<_, _>>(),
        })
    }

    fn line_now(&self, limits: &Limits, found: &Reading) -> Option<f64> {
        let (budget, start) = (limits.week?, Span::Week.start_of(found)?);
        Some(limits::budget_at(budget, start, found.week_reset, self.now))
    }

    fn head(&self, limits: &Limits, found: &Reading, per_point: [Option<f64>; 2]) -> String {
        let (passes, now) = (&self.passes, self.now);
        let mut parts = Vec::new();
        if let (Some(week), Some(per_point), Some(start)) =
            (limits.week, per_point[0], Span::Week.start_of(found))
        {
            let use_ = passes.total(start) / per_point;
            parts.push(UsageWords::week_part(
                use_,
                week,
                limits::budget_at(week, start, found.week_reset, now),
            ));
        }
        if let (Some(window), Some(per_point), Some(_)) =
            (limits.window, per_point[1], found.window)
        {
            let use_ = Span::Window
                .start_of(found)
                .map_or(0.0, |start| passes.total(start) / per_point);
            parts.push(UsageWords::window_part(use_, window));
        }
        UsageWords::limits_head(&parts)
    }

    fn drawn(
        &self,
        limits: &Limits,
        found: &Reading,
        per_point: Option<f64>,
        used: Option<f64>,
    ) -> Result<Value, Failure> {
        let (conn, passes, now) = (&*self.conn, &self.passes, self.now);
        let (Some(per_point), Some(used)) = (per_point, used) else {
            return Ok(Value::Null);
        };
        let last7 = now - Span::Week.length();
        let rows = passes.by_kind(last7);
        let facts = chart::Facts {
            limits,
            week_reset: found.week_reset,
            points: &Series::read(conn)?,
            now,
            used,
            one: hold::average_all(&rows) / per_point,
            minutes: passes.average_minutes(last7),
            running: hold::owed_units(passes, &rows) / per_point,
            held: Held::week(conn)?,
        };
        Ok(facts.chart().unwrap_or(Value::Null))
    }

    pub fn json(self) -> Result<Value, Failure> {
        let (state_dir, now) = (self.state_dir, self.now);
        let used = Providers::new(state_dir).used_clis();
        let has_claude = used.contains(&Cli::Claude);
        let has_agy = used.contains(&Cli::Agy);
        let limits = Limits::of(&Settings::of(state_dir).setting("usage"));
        let agy_line = if has_agy && self.agy_units > 0.0 {
            format!(
                "Antigravity: {:.1} M units this week on this Mac",
                self.agy_units / 1_000_000.0
            )
        } else {
            String::new()
        };
        let agy_groups = if has_agy {
            AgyAnswer::last(self.conn, state_dir, self.agy, now)?.groups
        } else {
            Vec::new()
        };
        let agy_meters: Vec<Value> = agy_groups
            .iter()
            .flat_map(|group| {
                let gname = group.name.clone();
                group.buckets.iter().map(move |bucket| {
                    let remaining = bucket.remaining_percent();
                    let used = bucket.used_percent();
                    json!({
                        "group": gname,
                        "id": bucket.id,
                        "name": bucket.name,
                        "window": bucket.window,
                        "remainingPercent": remaining,
                        "usedPercent": used,
                        "resetTime": bucket.reset_time,
                    })
                })
            })
            .collect();
        let waits_line = Held::waits_line(self.conn, now)?;
        let mut base = json!({
            "ok": true,
            "hasClaude": has_claude,
            "hasAgy": has_agy,
            "read": has_claude,
            "lines": [],
            "kinds": [],
            "failed": null,
            "spend": if has_claude { SPEND } else { "" },
            "limits": Self::view(&limits, None),
            "head": "",
            "waits": waits_line,
            "agyLine": agy_line,
            "agyMeters": agy_meters,
            "chart": null,
            "sources": []
        });
        let mut sources = Vec::new();
        let week_rows = self.passes.by_kind(now - Span::Week.length());
        let rows: Vec<_> = week_rows.iter().map(|(_, row)| row.clone()).collect();
        if !rows.is_empty() {
            base["kinds"] = json!(rows
                .iter()
                .map(|row| UsageWords::kind_row(row, None))
                .collect::<Vec<_>>());
        }
        if has_claude {
            match Current::now(self.conn, state_dir, self.link, now, &self.passes)? {
                Current::Off => {
                    base["read"] = json!(false);
                    base["lines"] = json!(UsageWords::off_lines(&rows));
                }
                Current::Failed { since, why } => {
                    base["failed"] = json!(UsageWords::failed(since, &why, now));
                    base["kinds"] = json!(rows
                        .iter()
                        .map(|row| UsageWords::kind_row(row, None))
                        .collect::<Vec<_>>());
                }
                Current::Read(found) => {
                    let per_point = [
                        Span::Week.learned(self.conn)?,
                        Span::Window.learned(self.conn)?,
                    ];
                    let shares = Span::ALL.map(|span| {
                        let start = span.start_of(&found)?;
                        let per_point = per_point[usize::from(span == Span::Window)]?;
                        Some(self.passes.total(start) / per_point)
                    });
                    let lines = [
                        UsageWords::share_line(
                            shares[0].filter(|_| limits.week.is_none()),
                            shares[1].filter(|_| limits.window.is_none()),
                        ),
                        Some(UsageWords::head(&found, now)),
                        found
                            .waiting
                            .map(|wait| UsageWords::waiting(wait, &found, now)),
                    ];
                    base["lines"] = json!(lines.into_iter().flatten().collect::<Vec<_>>());
                    let rows: Vec<_> = self
                        .passes
                        .by_kind(Span::Week.start_of(&found).unwrap_or(0))
                        .into_iter()
                        .map(|(_, row)| UsageWords::kind_row(&row, per_point[0]))
                        .collect();
                    base["kinds"] = json!(rows);
                    base["limits"] = Self::view(&limits, self.line_now(&limits, &found));
                    base["head"] = json!(self.head(&limits, &found, per_point));
                    base["chart"] = self.drawn(&limits, &found, per_point[0], shares[0])?;

                    let snaps = Series::read_snaps(self.conn, SourceId::Claude)?;
                    let held_week = Held::source_week(self.conn, SourceId::Claude)?;
                    let claude_waits = Held::waits_line_for(self.conn, SourceId::Claude, now)?;
                    let plan_name = found.kind.as_deref().unwrap_or("");
                    sources.push(SourceView::json(&SourceInput {
                        id: SourceId::Claude,
                        plan: plan_name,
                        week_used: found.week,
                        week_reset: found.week_reset,
                        window_used: found.window,
                        window_reset: found.window_reset,
                        read_at: found.at,
                        prwatch_used: shares[0].unwrap_or(0.0),
                        snaps: &snaps,
                        limits: &limits,
                        held_line: &claude_waits,
                        held_week,
                        now,
                    }));
                }
            }
        }
        if has_agy {
            for pool in AgyPoolReading::from_groups(&agy_groups, now) {
                let snaps = Series::read_snaps(self.conn, pool.source)?;
                let held_week = Held::source_week(self.conn, pool.source)?;
                let pool_waits = Held::waits_line_for(self.conn, pool.source, now)?;
                sources.push(SourceView::json(&SourceInput {
                    id: pool.source,
                    plan: "",
                    week_used: pool.week,
                    week_reset: pool.week_reset,
                    window_used: pool.window,
                    window_reset: pool.window_reset,
                    read_at: pool.at,
                    prwatch_used: 0.0,
                    snaps: &snaps,
                    limits: &limits,
                    held_line: &pool_waits,
                    held_week,
                    now,
                }));
            }
        }
        base["sources"] = json!(sources);
        Ok(base)
    }
}

#[cfg(test)]
#[path = "tests/answer.rs"]
mod tests;
