//! Which limit holds a pass of PR Watch's own, and until when. The limits are Settings' `usage` block: PR Watch's share
//! of the week (`week`, a budget spread over the week as `limits::budget_at` draws it) and of the 5-hour window
//! (`window`, a plain cap), and the two stops (`stop_week`, `stop_window`) at which your whole plan, every session of
//! yours too, is too full for PR Watch to start more. The first that holds wins, in this order: week stop, 5 h stop, week
//! budget (not in the week's last 12 hours), 5 h window.
//!
//! A pass starts when its use so far, what the passes that run are still expected to cost, and one average pass of its
//! kind (the last 7 days') stay under the limit. With the resume row on, the week budget works the other way: the
//! passes stop at the line and go on once PR Watch's use is under the line less the gap; no pass cost is counted.
//! Needs the read on, a reading, and the units a % costs learned; until then nothing is held.

use prw_core::config::Settings;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::wire::Failure;
use prw_core::{clock, notify};
use serde_json::json;

use crate::limits::{self, Limits};
use crate::reading::{self, Current};
use crate::share::{self, KindRow, Pass, Passes, Span};
use crate::{store, words};

/// The week's end, where the shares stop holding (the stops hold).
const LAST_HOURS: i64 = 12 * 3600;
const WAITS: &str = "usage-waits";
const HELD: &str = "usage-held";
const TOLD: &str = "usage-told";

/// What holds a pass: the limit's name and when the pass may start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Held {
    pub limit: &'static str,
    pub until: i64,
}

impl Held {
    /// The one-sentence reason a pass of this kind is held now, as a start refuses: "PR Watch waits for its week
    /// budget until about Tue 23:30".
    pub fn refusal(&self, now: i64) -> String {
        words::waits_told(self, now)
    }
}

/// One period of the plan, in % of it: the plan's own use, PR Watch's, what the running passes still cost, one more
/// pass; its reset (None for an idle window) and start.
struct Period {
    plan: f64,
    use_: f64,
    running: f64,
    one: f64,
    reset: Option<i64>,
    start: Option<i64>,
}

type Rows = [(String, KindRow)];

/// Units of one average pass among `rows`; 0 when no pass ran.
fn mean<'a>(rows: impl Iterator<Item = &'a (String, KindRow)>) -> f64 {
    let (passes, units) = rows.fold((0, 0.0), |(passes, units), (_, row)| {
        (passes + row.passes, units + row.units)
    });
    if passes == 0 {
        0.0
    } else {
        units / passes as f64
    }
}

/// Units of one average pass of any kind in the last 7 days; 0 when none ran.
pub fn average_all(rows: &Rows) -> f64 {
    mean(rows.iter())
}

/// Units of one average pass of `kind` in the last 7 days; a kind with no pass takes the average of every kind.
pub fn average(rows: &Rows, kind: &str) -> f64 {
    let key = share::kind_key(kind);
    if rows.iter().any(|(name, _)| name == key) {
        mean(rows.iter().filter(|(name, _)| name == key))
    } else {
        average_all(rows)
    }
}

/// What the passes that run now are still expected to cost, in units: each one's kind's average less its units so far,
/// never under 0.
pub fn owed_units(passes: &Passes, rows: &Rows) -> f64 {
    passes
        .open()
        .map(|pass| (average(rows, &pass.kind) - passes.units_of(pass)).max(0.0))
        .sum()
}

fn periods(
    conn: &mut Connection,
    state_dir: &StateDir,
    now: i64,
    kind: &str,
    passes: &Passes,
) -> Result<Option<[Option<Period>; 2]>, Failure> {
    let Current::Read(found) = reading::current(conn, state_dir, now, passes)? else {
        return Ok(None);
    };
    let rows = passes.by_kind(now - Span::Week.length());
    let (owed, one) = (owed_units(passes, &rows), average(&rows, kind));
    let mut made = [None, None];
    for (slot, span) in made.iter_mut().zip(Span::ALL) {
        let (Some(plan), Some(per_point)) = (found.used(span), share::learned(conn, span)?) else {
            continue;
        };
        let start = share::period_start(&found, span);
        *slot = Some(Period {
            plan,
            use_: start.map_or(0.0, |start| passes.total(start) / per_point),
            running: owed / per_point,
            one: one / per_point,
            reset: found.reset(span),
            start,
        });
    }
    Ok(Some(made))
}

fn stop_hold(stop: Option<f64>, name: &'static str, period: &Period) -> Option<Held> {
    let (stop, until) = (stop?, period.reset?);
    (period.plan + period.running + period.one >= stop).then_some(Held { limit: name, until })
}

/// True in the week's last 12 hours, where the shares stop holding.
fn last_hours(week: Option<&Period>, now: i64) -> bool {
    week.and_then(|week| week.reset)
        .is_some_and(|reset| reset - now <= LAST_HOURS)
}

/// The week budget's hold, as the resume row picks.
fn budget_hold(
    conn: &mut Connection,
    limits: &Limits,
    week: &Period,
    now: i64,
) -> Result<Option<Held>, Failure> {
    let was = week_held(conn)?;
    let (Some(budget), Some(reset), Some(start)) = (limits.week, week.reset, week.start) else {
        store::put(conn, HELD, "week", &json!(false))?;
        return Ok(None);
    };
    if last_hours(Some(week), now) {
        store::put(conn, HELD, "week", &json!(false))?;
        return Ok(None);
    }
    let line = limits::budget_at(budget, start, reset, now);
    let need = if limits.resume {
        let gap = limits
            .gap
            .filter(|gap| *gap > 0.0)
            .unwrap_or_else(|| limits::default_gap(budget));
        let stopped = week.use_ >= line || (was && week.use_ >= line - gap);
        store::put(conn, HELD, "week", &json!(stopped))?;
        if !stopped {
            return Ok(None);
        }
        week.use_ + gap
    } else {
        store::put(conn, HELD, "week", &json!(false))?;
        if limits::fits(week.use_, week.running, week.one, line) {
            return Ok(None);
        }
        week.use_ + week.running + week.one
    };
    let until = limits::until_line(budget, start, reset, need).min(reset - LAST_HOURS);
    Ok(Some(Held {
        limit: "week budget",
        until,
    }))
}

fn decide(
    conn: &mut Connection,
    state_dir: &StateDir,
    kind: &str,
    now: i64,
    passes: &Passes,
) -> Result<Option<Held>, Failure> {
    if !reading::on(state_dir) {
        return Ok(None);
    }
    let limits = limits::settings(&Settings::of(state_dir).setting("usage"));
    let Some([week, window]) = periods(conn, state_dir, now, kind, passes)? else {
        return Ok(None);
    };
    if let Some(held) = week
        .as_ref()
        .and_then(|week| stop_hold(limits.stop_week, "week stop", week))
    {
        return Ok(Some(held));
    }
    if let Some(held) = window
        .as_ref()
        .and_then(|window| stop_hold(limits.stop_window, "5 h stop", window))
    {
        return Ok(Some(held));
    }
    if let Some(week) = &week {
        if let Some(held) = budget_hold(conn, &limits, week, now)? {
            return Ok(Some(held));
        }
    }
    let capped = |window: &Period| {
        let (cap, reset) = (limits.window?, window.reset?);
        (!last_hours(week.as_ref(), now)
            && !limits::fits(window.use_, window.running, window.one, cap))
        .then_some(Held {
            limit: "5 h window",
            until: reset,
        })
    };
    Ok(window.as_ref().and_then(capped))
}

/// The limit that holds a pass of `kind` now, or None. Keeps the answer for the tab, and tells the person once a day.
pub fn check(
    conn: &mut Connection,
    state_dir: &StateDir,
    kind: &str,
    now: i64,
    passes: &[Pass],
) -> Result<Option<Held>, Failure> {
    if !reading::on(state_dir) {
        store::del(conn, WAITS, kind)?;
        return Ok(None);
    }
    let answer = decide(conn, state_dir, kind, now, &Passes::of(passes))?;
    match &answer {
        Some(held) => {
            store::put(
                conn,
                WAITS,
                kind,
                &json!({"limit": held.limit, "until": held.until}),
            )?;
            tell(conn, state_dir, held, now)?;
        }
        None => store::del(conn, WAITS, kind)?,
    }
    Ok(answer)
}

/// One notification a day: PR Watch waits, for which limit and until about when.
fn tell(conn: &mut Connection, state_dir: &StateDir, held: &Held, now: i64) -> Result<(), Failure> {
    let day = clock::day(now);
    if store::get(conn, TOLD, "day")? == json!(day) {
        return Ok(());
    }
    store::put(conn, TOLD, "day", &json!(day))?;
    if Settings::of(state_dir).notifications_on() {
        notify::send("PR Watch", &words::waits_told(held, now), "");
    }
    Ok(())
}

/// True while the week budget holds a pass back (the resume row keeps it until the use is under the resume line).
pub fn week_held(conn: &Connection) -> Result<bool, Failure> {
    Ok(store::get(conn, HELD, "week")? == json!(true))
}

/// "Waits: week budget · goes on about Tue 23:30" while a limit holds a pass (the soonest to go on), else "".
pub fn waits_line(conn: &Connection, now: i64) -> Result<String, Failure> {
    let mut soonest: Option<(String, i64)> = None;
    for (_, text) in prw_core::keep::notes(conn, WAITS)? {
        let one: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
        if let (Some(limit), Some(until)) = (one["limit"].as_str(), one["until"].as_i64()) {
            if until > now && soonest.as_ref().is_none_or(|(_, best)| until < *best) {
                soonest = Some((limit.to_string(), until));
            }
        }
    }
    Ok(soonest.map_or_else(String::new, |(limit, until)| {
        words::waits(&limit, until, now)
    }))
}
