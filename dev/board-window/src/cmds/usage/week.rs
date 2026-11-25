// The week's figure (twin of usage/reading.ts and tenths.ts): the live numbers /usage shows (from Anthropic, kept 5 min
// in usage-live.json, real.rs), else the last real reading plus what was used since (usage-anchor.json), else the
// calibration's estimate (usage-calibration.json), less the points this week's falls gave back (falls.rs); the live week's
// tenths. Times are written as the node run reads them: ISO with the zone +00:00.
use super::falls::Falls;
use super::logs::Row;
use super::real::Real;
use super::{World, HOUR, WEEK};
use serde_json::{json, Map, Value};

#[derive(Clone, Copy)]
pub struct WeekAt {
    pub used: f64,
    pub reset: i64,
    pub now: i64,
}

const TOP: f64 = 0.9; // held below the next whole %: a live 37 % stays 37.0 to 37.9

/// A reading of the last real numbers plus what was used since: the week and its reset, the 5 h window (its % now and
/// its reset) only while that window is open
struct Anchored {
    week: f64,
    week_reset: i64,
    window: Option<(f64, i64)>,
    at: i64, // the moment of the last reading
}

impl Anchored {
    /// When the live numbers cannot be read: the last real reading plus what was used since, in % (units since the reading /
    /// units per %); none when there is no reading in this week
    fn read(w: &World, rows: &[Row], cal: &Value, now: i64) -> Option<Anchored> {
        let a = w.json(&w.usage("usage-anchor.json"))?;
        let a = a.as_object()?;
        let at = w.moment(a.get("at")?.as_str()?)?;
        let week_reset = w.moment(a.get("week_reset")?.as_str()?)?;
        match a.get("window_reset")? {
            Value::String(t) if !t.is_empty() && w.moment(t).is_none() => return None,
            _ => {}
        }
        if now >= week_reset {
            return None; // a new week: the calibration's estimate takes over
        }
        let after = Row::sum(rows, |r| r.at >= at);
        let week = Reading::with_tenths(w, a, rows, at, Reading::per_pct(cal)); // the reading's tenths, then what came after it
        let more = if week >= 100.0 {
            0.0
        } else {
            after / Reading::per_pct(cal)?
        }; // at the limit: the API credit, not the week
        let window = a
            .get("window_reset")
            .and_then(Value::as_str)
            .and_then(|t| w.moment(t))
            .filter(|reset| now < *reset)
            .and_then(|reset| {
                let per = cal["window_per_pct"].as_f64()?;
                Some((
                    a.get("window").and_then(Value::as_f64).unwrap_or(0.0) + after / per,
                    reset,
                ))
            });
        Some(Anchored {
            week: week + more,
            week_reset,
            window,
            at,
        })
    }
}

/// Where a reading came from
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Source {
    Live,
    Anchor,
    Estimate,
}

/// The week as the gate reads it: `used` with its tenths, `week` as /usage shows it (whole when live), its reset, and the
/// 5 h window: its % and its reset (a live window with no reset open is 0 %, none open; none: the plan has no 5 h window)
pub struct Reading {
    pub used: f64,
    pub week: f64,
    pub week_reset: i64,
    pub window: Option<f64>,
    pub window_reset: Option<i64>,
    pub source: Source,
    pub read_at: Option<i64>, // the last reading's moment; only the anchor has one
    pub plan: Option<String>, // the plan's type as the login named it at the last live read
    pub no_window: bool,      // the last live answer listed no 5 h window: the plan has none
}

impl Reading {
    pub(super) fn same_reset(a: Option<i64>, b: Option<i64>) -> bool {
        matches!((a, b), (Some(a), Some(b)) if (a - b).abs() < HOUR) // the same weekly reset, give or take its seconds
    }

    /// The live `week` with tenths: the whole % plus `units` (what this Mac used since it went up to it) over `per_pct`, to
    /// one decimal, at most x.9; as it is when it is not whole, with no rise to this whole % seen, or no calibration; and at
    /// the limit (100 %) it stays 100: what runs after it is on the API credit
    fn finer(week: f64, rose: &Value, units: f64, per_pct: Option<f64>) -> f64 {
        let whole = week.floor();
        let Some(per_pct) = per_pct.filter(|p| *p != 0.0) else {
            return week;
        };
        if week >= 100.0 || week != whole || !rose.is_object() || rose["to"].as_f64() != Some(whole)
        {
            return week;
        }
        (((week + units / per_pct).min(whole + TOP)) * 10.0).round() / 10.0
    }

    /// A real reading's week with its tenths: what this Mac used from when its whole % went up to `until`
    fn with_tenths(
        w: &World,
        reading: &Map<String, Value>,
        rows: &[Row],
        until: i64,
        per_pct: Option<f64>,
    ) -> f64 {
        let week = reading.get("week").and_then(Value::as_f64).unwrap_or(0.0);
        let rose = reading.get("rose").cloned().unwrap_or(Value::Null);
        let Some(since) = rose["at"].as_str().and_then(|t| w.moment(t)) else {
            return week;
        };
        Reading::finer(
            week,
            &rose,
            Row::sum(rows, |r| since <= r.at && r.at < until),
            per_pct,
        )
    }

    fn per_pct(cal: &Value) -> Option<f64> {
        cal["week_per_pct"].as_f64()
    }

    /// The live week's % with tenths, by the calibration; its whole % with no rise seen, no calibration, or no figure in it
    fn live_week(w: &World, real: &Real, now: i64, rows: &[Row]) -> f64 {
        if !real
            .raw
            .get("rose")
            .is_some_and(|r| r.as_object().is_some_and(|o| !o.is_empty()))
        {
            return real.week;
        }
        let Some(per_pct) = w
            .json(&w.usage("usage-calibration.json"))
            .as_ref()
            .and_then(Reading::per_pct)
        else {
            return real.week;
        };
        Reading::with_tenths(w, &real.raw, rows, now, Some(per_pct))
    }

    /// The week reset now, from the one /usage gave: the week moves on in whole weeks
    fn week_reset_now(w: &World, cal: &Value, now: i64) -> Option<i64> {
        let mut reset = w.moment(cal["week_reset"].as_str()?)?;
        while reset <= now {
            reset += WEEK;
        }
        Some(reset)
    }

    /// The 5 h window now by the calibration (reading.ts windows()): the first reply after the last window ended starts the
    /// next one; none when no reply has come since, or the calibration has no window reset
    fn window_now(w: &World, rows: &[Row], cal: &Value, now: i64) -> Option<(i64, i64)> {
        let reset = w.moment(cal["window_reset"].as_str()?)?;
        let (mut start, mut end) = (reset - 5 * HOUR, reset);
        let mut times: Vec<i64> = rows.iter().map(|r| r.at).collect();
        times.sort_unstable();
        while end <= now {
            let later = *times.iter().find(|t| **t >= end)?;
            (start, end) = (later, later + 5 * HOUR);
        }
        Some((start, end))
    }

    /// The plan's type and whether it has no 5 h window, from the last live answer (usage-anchor.json, which every live read
    /// writes): an old file without the keys gives none and false (unknown keeps today's look)
    fn plan_of(w: &World) -> (Option<String>, bool) {
        let a = w.json(&w.usage("usage-anchor.json")).unwrap_or(Value::Null);
        (
            a["plan"]
                .as_str()
                .filter(|k| !k.is_empty())
                .map(str::to_string),
            a["five_hour"] == json!(false),
        )
    }

    /// The week now: live with its tenths, else the last reading plus what was used since, else the calibration's estimate
    /// (less the points the week's falls gave back); none with no calibration. `rows`: the last 7 days' replies (enough: the week
    /// and its last reading are within them)
    pub fn read(w: &World, now: i64, rows: &[Row]) -> Option<Reading> {
        let live = Real::live(w, now);
        let (plan, no_window) = Reading::plan_of(w); // after the live read: it may have just written the anchor
        if let Some(real) = live {
            let window_reset = real
                .raw
                .get("window_reset")
                .and_then(Value::as_str)
                .and_then(|t| w.moment(t));
            let window = real.raw.get("window").and_then(Value::as_f64).map(|v| {
                if window_reset.is_some() {
                    v
                } else {
                    0.0
                }
            });
            return Some(Reading {
                used: Reading::live_week(w, &real, now, rows),
                week: real.week,
                week_reset: real.week_reset,
                window,
                window_reset,
                source: Source::Live,
                read_at: None,
                plan,
                no_window,
            });
        }
        let cal = w.json(&w.usage("usage-calibration.json"))?;
        if let Some(kept) = Anchored::read(w, rows, &cal, now) {
            let (window, window_reset) = kept
                .window
                .map_or((None, None), |(p, r)| (Some(p), Some(r)));
            return Some(Reading {
                used: kept.week,
                week: kept.week,
                week_reset: kept.week_reset,
                window,
                window_reset,
                source: Source::Anchor,
                read_at: Some(kept.at),
                plan,
                no_window,
            });
        }
        let week_reset = Reading::week_reset_now(w, &cal, now)?;
        let back = Falls::read(w, week_reset).back();
        let used = (Row::sum(rows, |r| r.at >= week_reset - WEEK) / Reading::per_pct(&cal)? - back)
            .max(0.0);
        let window_pct = |start: i64| {
            cal["window_per_pct"]
                .as_f64()
                .map(|per| Row::sum(rows, |r| r.at >= start) / per)
        };
        let (window, window_reset) = match Reading::window_now(w, rows, &cal, now) {
            Some((start, end)) if window_pct(start).is_some() => (window_pct(start), Some(end)),
            _ => (None, None),
        };
        Some(Reading {
            used,
            week: used,
            week_reset,
            window,
            window_reset,
            source: Source::Estimate,
            read_at: None,
            plan,
            no_window,
        })
    }

    /// [the week's % used, its reset]; none with no calibration
    pub fn week_now(w: &World, now: i64, rows: &[Row]) -> Option<(f64, i64)> {
        Reading::read(w, now, rows).map(|r| (r.used, r.week_reset))
    }
}
