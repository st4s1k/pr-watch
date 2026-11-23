//! GET /api/usage, the Usage tab:
//! `{"ok", "read" (the switch), "lines" (what to say, the first one the lead: PR Watch's share, then the plan's head),
//! "kinds" (a row per kind of session: label, facts, share), "failed" (why the plan cannot be read, else null), "spend",
//! "limits" (the settings as set, with the gap and the resume line), "head" (PR Watch's use against its limits),
//! "waits" (what holds it now, else ""), "chart" (the week's and the day's lines, `Facts::chart`, else null)}`.

use prw_core::config::Settings;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::usagelimits::UsageChoices;
use prw_core::wire::Failure;
use serde_json::{json, Value};

use crate::chart;
use crate::hold::{self, Held};
use crate::limits::{self, Limits};
use crate::reading::{Current, Reading};
use crate::series::Series;
use crate::share::{Pass, Passes, Span};
use crate::words::{UsageWords, SPEND};

fn number(value: f64) -> Value {
    if value.fract() == 0.0 && value.abs() < 1e12 {
        json!(value as i64)
    } else {
        json!(value)
    }
}

fn set(value: Option<f64>) -> Value {
    value.map_or(Value::Null, number)
}

/// The Usage tab's answer, from the plan's reading, PR Watch's passes and the limits of Settings.
pub struct Answer<'a> {
    conn: &'a mut Connection,
    state_dir: &'a StateDir,
    now: i64,
    passes: Passes,
}

impl<'a> Answer<'a> {
    pub fn new(
        conn: &'a mut Connection,
        state_dir: &'a StateDir,
        now: i64,
        passes: &[Pass],
    ) -> Answer<'a> {
        Answer {
            conn,
            state_dir,
            now,
            passes: Passes::of(passes),
        }
    }

    /// The limits as the tab draws them: the settings as set, `gap` what the resume row shows (the one set, else the default
    /// of the budget), `shares` and `stops` the choices of the budget and stop lists, `gaps` the default gap of each budget,
    /// `resumeAt` the resume line now (the budget line `line` less the gap).
    fn view(limits: &Limits, line: Option<f64>) -> Value {
        let gap = limits
            .gap
            .filter(|gap| *gap > 0.0)
            .or(limits.week.map(limits::default_gap));
        let resume = line
            .zip(gap)
            .map(|(line, gap)| ((line - gap).max(0.0) * 10.0).round() / 10.0);
        json!({
            "week": set(limits.week), "window": set(limits.window), "stop_week": set(limits.stop_week),
            "stop_window": set(limits.stop_window), "resume": limits.resume, "gap": set(gap), "resumeAt": set(resume),
            "shares": UsageChoices::SHARES, "stops": UsageChoices::STOPS,
            "gaps": UsageChoices::SHARES.iter().map(|budget| (budget.to_string(), number(limits::default_gap(*budget as f64)))).collect::<serde_json::Map<_, _>>(),
        })
    }

    fn line_now(&self, limits: &Limits, found: &Reading) -> Option<f64> {
        let (budget, start) = (limits.week?, Span::Week.start_of(found)?);
        Some(limits::budget_at(budget, start, found.week_reset, self.now))
    }

    /// PR Watch's use against its limits, "" while none is set or the units a % costs are not learned.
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

    /// The chart's numbers, null while there is no week budget, no units a % costs, no use or no pace yet.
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

    /// The answer.
    pub fn json(self) -> Result<Value, Failure> {
        let (state_dir, now) = (self.state_dir, self.now);
        let limits = Limits::of(&Settings::of(state_dir).setting("usage"));
        let mut base = json!({"ok": true, "read": true, "lines": [], "kinds": [], "failed": null, "spend": SPEND,
        "limits": Self::view(&limits, None), "head": "", "waits": "", "chart": null});
        let week_rows = self.passes.by_kind(now - Span::Week.length());
        let rows: Vec<_> = week_rows.iter().map(|(_, row)| row.clone()).collect();
        match Current::now(self.conn, state_dir, now, &self.passes)? {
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
                    UsageWords::share_line(shares[0], shares[1]),
                    Some(UsageWords::head(&found, now)),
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
                base["waits"] = json!(Held::waits_line(self.conn, now)?);
                base["chart"] = self.drawn(&limits, &found, per_point[0], shares[0])?;
            }
        }
        Ok(base)
    }
}
