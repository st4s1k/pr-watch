//! GET /api/usage, the Usage tab:
//! `{"ok", "read" (the switch), "lines" (what to say, the first one the lead: PR Watch's share, then the plan's head),
//! "kinds" (a row per kind of session: label, facts, share), "failed" (why the plan cannot be read, else null), "spend",
//! "limits" (the settings as set, with the gap and the resume line), "head" (PR Watch's use against its limits),
//! "waits" (what holds it now, else ""), "chart" (the week's and the day's lines, `chart::build`, else null)}`.

use prw_core::config::Settings;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::wire::Failure;
use serde_json::{json, Value};

use crate::limits::{self, Limits};
use crate::reading::{self, Current, Reading};
use crate::share::{self, Pass, Passes, Span};
use crate::{chart, hold, series, words};

/// What PR Watch may use of the week or the window, in %: the choices the page offers, and their default gaps.
const SHARES: [f64; 5] = [5.0, 10.0, 20.0, 30.0, 50.0];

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

/// The limits as the tab draws them: the settings as set, `gap` what the resume row shows (the one set, else the default
/// of the budget), `gaps` the default gap of each budget the dropdown offers, `resumeAt` the resume line now (the budget
/// line `line` less the gap).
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
        "gaps": SHARES.iter().map(|budget| (budget.to_string(), number(limits::default_gap(*budget)))).collect::<serde_json::Map<_, _>>(),
    })
}

fn line_now(limits: &Limits, found: &Reading, now: i64) -> Option<f64> {
    let (budget, start) = (limits.week?, share::period_start(found, Span::Week)?);
    Some(limits::budget_at(budget, start, found.week_reset, now))
}

/// PR Watch's use against its limits, "" while none is set or the units a % costs are not learned.
fn head(
    limits: &Limits,
    found: &Reading,
    passes: &Passes,
    per_point: [Option<f64>; 2],
    now: i64,
) -> String {
    let mut parts = Vec::new();
    if let (Some(week), Some(per_point), Some(start)) = (
        limits.week,
        per_point[0],
        share::period_start(found, Span::Week),
    ) {
        let use_ = passes.total(start) / per_point;
        parts.push(words::week_part(
            use_,
            week,
            limits::budget_at(week, start, found.week_reset, now),
        ));
    }
    if let (Some(window), Some(per_point), Some(_)) = (limits.window, per_point[1], found.window) {
        let use_ = share::period_start(found, Span::Window)
            .map_or(0.0, |start| passes.total(start) / per_point);
        parts.push(words::window_part(use_, window));
    }
    words::limits_head(&parts)
}

/// The chart's numbers, null while there is no week budget, no units a % costs, no use or no pace yet.
fn drawn(
    conn: &Connection,
    limits: &Limits,
    found: &Reading,
    passes: &Passes,
    per_point: Option<f64>,
    used: Option<f64>,
    now: i64,
) -> Result<Value, Failure> {
    let (Some(per_point), Some(used)) = (per_point, used) else {
        return Ok(Value::Null);
    };
    let last7 = now - Span::Week.length();
    let rows = passes.by_kind(last7);
    let facts = chart::Facts {
        limits,
        week_reset: found.week_reset,
        points: &series::read(conn)?,
        now,
        used,
        one: hold::average_all(&rows) / per_point,
        minutes: passes.average_minutes(last7),
        running: hold::owed_units(passes, &rows) / per_point,
        held: hold::week_held(conn)?,
    };
    Ok(chart::build(&facts).unwrap_or(Value::Null))
}

pub fn answer(
    conn: &mut Connection,
    state_dir: &StateDir,
    now: i64,
    passes: &[Pass],
) -> Result<Value, Failure> {
    let passes = Passes::of(passes);
    let limits = limits::settings(&Settings::of(state_dir).setting("usage"));
    let mut base = json!({"ok": true, "read": true, "lines": [], "kinds": [], "failed": null, "spend": words::SPEND,
        "limits": view(&limits, None), "head": "", "waits": "", "chart": null});
    let week_rows = passes.by_kind(now - Span::Week.length());
    let rows: Vec<_> = week_rows.iter().map(|(_, row)| row.clone()).collect();
    match reading::current(conn, state_dir, now, &passes)? {
        Current::Off => {
            base["read"] = json!(false);
            base["lines"] = json!(words::off_lines(&rows));
        }
        Current::Failed { since, why } => {
            base["failed"] = json!(words::failed(since, &why, now));
            base["kinds"] = json!(rows
                .iter()
                .map(|row| words::kind_row(row, None))
                .collect::<Vec<_>>());
        }
        Current::Read(found) => {
            let per_point = [
                share::learned(conn, Span::Week)?,
                share::learned(conn, Span::Window)?,
            ];
            let shares = Span::ALL.map(|span| {
                let start = share::period_start(&found, span)?;
                let per_point = per_point[usize::from(span == Span::Window)]?;
                Some(passes.total(start) / per_point)
            });
            let lines = [
                words::share_line(shares[0], shares[1]),
                Some(words::head(&found, now)),
            ];
            base["lines"] = json!(lines.into_iter().flatten().collect::<Vec<_>>());
            let rows: Vec<_> = passes
                .by_kind(share::period_start(&found, Span::Week).unwrap_or(0))
                .into_iter()
                .map(|(_, row)| words::kind_row(&row, per_point[0]))
                .collect();
            base["kinds"] = json!(rows);
            base["limits"] = view(&limits, line_now(&limits, &found, now));
            base["head"] = json!(head(&limits, &found, &passes, per_point, now));
            base["waits"] = json!(hold::waits_line(conn, now)?);
            base["chart"] = drawn(conn, &limits, &found, &passes, per_point[0], shares[0], now)?;
        }
    }
    Ok(base)
}
