use std::collections::BTreeMap;

use num_traits::ToPrimitive;
use prw_answers::usage::{
    AgyMeter, UsageAnswer, UsageKind, UsageLimits, UsageMode, UsageProviders, UsageSource,
};
use prw_core::cli::provider::Provider;
use prw_core::cli::providers::Providers;
use prw_core::cli::Cli;
use prw_core::config::Settings;
use prw_core::errorreport::ErrorReporter;
use prw_store::store::Db;
use prw_types::failure::Failure;
use prw_types::statedir::StateDir;
use prw_types::usagelimits::UsageChoices;
use serde_json::Value;

use crate::agy::{AgyAnswer, AgyPoolReading, SourceId};
pub use crate::agy::{AgyUsage, RealAgyUsage};
use crate::held::Held;
use crate::limits::{self, Limits, Mode};
use crate::reading::{Current, Reading};
use crate::series::Series;
use crate::share::{Pass, Passes, Span};
use crate::sourcechart::{SourceInput, SourceView};
use crate::words::{UsageWords, SPEND};

pub struct Answer<'a> {
    conn: &'a mut Db,
    state_dir: &'a StateDir,
    link: &'a dyn Provider,
    agy: &'a dyn AgyUsage,
    now: i64,
    passes: &'a [Pass],
    errors: &'a dyn ErrorReporter,
}

impl<'a> Answer<'a> {
    pub fn new(
        conn: &'a mut Db,
        state_dir: &'a StateDir,
        link: &'a dyn Provider,
        agy: &'a dyn AgyUsage,
        now: i64,
        passes: &'a [Pass],
        errors: &'a dyn ErrorReporter,
    ) -> Answer<'a> {
        Answer {
            conn,
            state_dir,
            link,
            agy,
            now,
            passes,
            errors,
        }
    }

    fn view(limits: &Limits, line: Option<f64>) -> UsageLimits {
        let gap = limits.week.map_or_else(
            || limits.positive_gap(),
            |budget| Some(limits.gap_for(budget)),
        );
        let resume_at = line
            .zip(gap)
            .map(|(line, gap)| ((line - gap).max(0.0) * 10.0).round() / 10.0);
        let gaps: BTreeMap<String, f64> = UsageChoices::SHARES
            .iter()
            .map(|budget| {
                (
                    budget.to_string(),
                    limits::default_gap(budget.to_f64().unwrap_or_default()),
                )
            })
            .collect();
        let mut out = UsageLimits {
            week: limits.week,
            window: limits.window,
            stop_week: limits.stop_week,
            stop_window: limits.stop_window,
            resume: limits.resume,
            gap,
            resume_at,
            mode: limits.mode.key().to_string(),
            follow_line: limits.follow_line,
            points: limits.points,
            keep_day: limits.keep_day,
            pause_start: limits.pause_start,
            corner: limits.corner,
            spend: limits.spend,
            spend_at: limits.spend_at,
            spend_end: limits.spend_end,
            modes: Mode::ALL
                .iter()
                .map(|m| UsageMode {
                    key: m.key().to_string(),
                    label: m.label().to_string(),
                })
                .collect(),
            shares: UsageChoices::SHARES
                .iter()
                .filter_map(|v| u32::try_from(*v).ok())
                .collect(),
            stops: UsageChoices::STOPS
                .iter()
                .filter_map(|v| u32::try_from(*v).ok())
                .collect(),
            gaps,
            share_words: Vec::new(),
            stop_words: Vec::new(),
        };
        out.fill_words();
        out
    }

    fn line_now(&self, limits: &Limits, found: &Reading) -> Option<f64> {
        let (budget, start) = (limits.week?, Span::Week.start_of(found)?);
        Some(limits::budget_at(budget, start, found.week_reset, self.now))
    }

    fn head(
        &self,
        passes: &Passes,
        limits: &Limits,
        found: &Reading,
        per_point: [Option<f64>; 2],
    ) -> String {
        let now = self.now;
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

    fn claude_section(
        &mut self,
        passes: &Passes,
        base: &mut UsageAnswer,
        sources: &mut Vec<UsageSource>,
        limits: &Limits,
        rows: &[crate::share::KindRow],
    ) -> Result<(), Failure> {
        let (state_dir, now) = (self.state_dir, self.now);
        match Current::now(self.conn, state_dir, self.link, now, passes, self.errors)? {
            Current::Off => {
                base.read = false;
                base.lines = UsageWords::off_lines(rows);
            }
            Current::Failed { since, why } => {
                base.failed = Some(UsageWords::failed(since, &why, now));
                base.kinds = rows
                    .iter()
                    .map(|row| UsageWords::kind_row_typed(row, None))
                    .collect();
            }
            Current::Read(found) => {
                let per_point = [
                    Span::Week.learned(self.conn)?,
                    Span::Window.learned(self.conn)?,
                ];
                let shares = Span::ALL.map(|span| {
                    let start = span.start_of(&found)?;
                    let per_point = per_point[usize::from(span == Span::Window)]?;
                    Some(passes.total(start) / per_point)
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
                base.lines = lines.into_iter().flatten().collect();
                let rows: Vec<UsageKind> = passes
                    .by_kind(Span::Week.start_of(&found).unwrap_or(0))
                    .into_iter()
                    .map(|(_, row)| UsageWords::kind_row_typed(&row, per_point[0]))
                    .collect();
                base.kinds = rows;
                base.limits = Self::view(limits, self.line_now(limits, &found));
                base.head = self.head(passes, limits, &found, per_point);

                let snaps = Series::read_snaps(self.conn, SourceId::Claude)?;
                let held_week = Held::source_week(self.conn, SourceId::Claude)?;
                let claude_waits = Held::waits_line_for(self.conn, SourceId::Claude, now)?;
                let plan_name = found.kind.as_deref().unwrap_or("");
                sources.push(SourceView::typed(&SourceInput {
                    id: SourceId::Claude,
                    plan: plan_name,
                    week_used: found.week,
                    week_reset: found.week_reset,
                    window_used: found.window,
                    window_reset: found.window_reset,
                    read_at: found.at,
                    prwatch_used: shares[0].unwrap_or(0.0),
                    snaps: &snaps,
                    limits,
                    held_line: &claude_waits,
                    held_week,
                    now,
                }));
            }
        }
        Ok(())
    }

    fn agy_sources(
        &self,
        agy_groups: &[prw_core::cli::usagegroup::UsageGroup],
        limits: &Limits,
        sources: &mut Vec<UsageSource>,
    ) -> Result<(), Failure> {
        let now = self.now;
        for pool in AgyPoolReading::from_groups(agy_groups, now) {
            let snaps = Series::read_snaps(self.conn, pool.source)?;
            let held_week = Held::source_week(self.conn, pool.source)?;
            let pool_waits = Held::waits_line_for(self.conn, pool.source, now)?;
            sources.push(SourceView::typed(&SourceInput {
                id: pool.source,
                plan: "",
                week_used: pool.week,
                week_reset: pool.week_reset,
                window_used: pool.window,
                window_reset: pool.window_reset,
                read_at: pool.at,
                prwatch_used: 0.0,
                snaps: &snaps,
                limits,
                held_line: &pool_waits,
                held_week,
                now,
            }));
        }
        Ok(())
    }

    pub fn typed(mut self) -> Result<UsageAnswer, Failure> {
        let (state_dir, now) = (self.state_dir, self.now);
        let used = Providers::new(state_dir).used_clis();
        let has_claude = used.contains(&Cli::Claude);
        let has_agy = used.contains(&Cli::Agy);
        let limits = Limits::of(&Settings::of(state_dir).setting("usage"));
        let agy_answer = if has_agy {
            Some(AgyAnswer::last(self.conn, state_dir, self.agy, now)?)
        } else {
            None
        };
        let agy_cant_read = agy_answer.as_ref().is_some_and(|answer| answer.cant_read);
        let agy_groups = agy_answer.map(|answer| answer.groups).unwrap_or_default();
        let agy_units = if has_agy && !agy_cant_read {
            Passes::agy_units_since(self.passes, now - Span::Week.length())
        } else {
            0.0
        };
        let agy_line = if agy_cant_read {
            "Antigravity: can't read its usage".to_string()
        } else if has_agy && agy_units > 0.0 {
            format!(
                "Antigravity: {:.1} M units this week on this Mac",
                agy_units / 1_000_000.0
            )
        } else {
            String::new()
        };
        let agy_meters: Vec<AgyMeter> = agy_groups
            .iter()
            .flat_map(|group| {
                let gname = group.name.clone();
                group.buckets.iter().map(move |bucket| {
                    let remaining_percent = bucket.remaining_percent();
                    let used_percent = bucket.used_percent();
                    AgyMeter {
                        group: gname.clone(),
                        id: bucket.id.clone(),
                        name: bucket.name.clone(),
                        window: bucket.window.clone(),
                        remaining_percent,
                        used_percent,
                        reset_time: bucket.reset_time.clone(),
                    }
                })
            })
            .collect();
        let waits = Held::waits_line(self.conn, now)?;
        let mut base = UsageAnswer {
            ok: true,
            providers: UsageProviders {
                claude: has_claude,
                agy: has_agy,
            },
            message: String::new(),
            read: has_claude,
            lines: Vec::new(),
            kinds: Vec::new(),
            failed: None,
            spend: if has_claude {
                SPEND.to_string()
            } else {
                String::new()
            },
            limits: Self::view(&limits, None),
            head: String::new(),
            waits,
            agy_line,
            agy_meters,
            sources: Vec::new(),
        };
        let mut sources = Vec::new();
        if has_claude {
            let since = now - Span::Week.length();
            let claude_passes = Passes::of_since(self.passes, since);
            let week_rows = claude_passes.by_kind(since);
            let rows: Vec<_> = week_rows.iter().map(|(_, row)| row.clone()).collect();
            if !rows.is_empty() {
                base.kinds = rows
                    .iter()
                    .map(|row| UsageWords::kind_row_typed(row, None))
                    .collect();
            }
            self.claude_section(&claude_passes, &mut base, &mut sources, &limits, &rows)?;
        }
        if has_agy {
            self.agy_sources(&agy_groups, &limits, &mut sources)?;
        }
        base.sources = sources;
        Ok(base)
    }

    pub fn json(self) -> Result<Value, Failure> {
        Ok(serde_json::to_value(self.typed()?).unwrap_or(Value::Null))
    }
}

#[cfg(test)]
#[path = "tests/answer.rs"]
mod tests;
