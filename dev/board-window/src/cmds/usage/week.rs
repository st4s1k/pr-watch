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

const TOP: f64 = 0.9;

struct Anchored {
    week: f64,
    week_reset: i64,
    window: Option<(f64, i64)>,
    at: i64,
}

impl Anchored {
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
            return None;
        }
        let after = Row::sum(rows, |r| r.at >= at);
        let week = Reading::with_tenths(w, a, rows, at, Reading::per_pct(cal));
        let more = if week >= 100.0 {
            0.0
        } else {
            after / Reading::per_pct(cal)?
        };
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

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Source {
    Live,
    Anchor,
    Estimate,
}

pub struct Reading {
    pub used: f64,
    pub week: f64,
    pub week_reset: i64,
    pub window: Option<f64>,
    pub window_reset: Option<i64>,
    pub source: Source,
    pub read_at: Option<i64>,
    pub plan: Option<String>,
    pub no_window: bool,
}

impl Reading {
    pub(super) fn same_reset(a: Option<i64>, b: Option<i64>) -> bool {
        matches!((a, b), (Some(a), Some(b)) if (a - b).abs() < HOUR)
    }

    fn finer(week: f64, rose: &Value, units: f64, per_pct: Option<f64>) -> f64 {
        let whole = week.floor();
        let Some(per_pct) = per_pct.filter(|p| *p != 0.0) else {
            return week;
        };
        if week >= 100.0
            || (week - whole).abs() >= f64::EPSILON
            || !rose.is_object()
            || rose["to"].as_f64() != Some(whole)
        {
            return week;
        }
        (((week + units / per_pct).min(whole + TOP)) * 10.0).round() / 10.0
    }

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

    fn live_week(w: &World, real: &Real, now: i64, rows: &[Row]) -> f64 {
        if real
            .raw
            .get("rose")
            .is_none_or(|r| r.as_object().is_none_or(serde_json::Map::is_empty))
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

    fn week_reset_now(w: &World, cal: &Value, now: i64) -> Option<i64> {
        let mut reset = w.moment(cal["week_reset"].as_str()?)?;
        while reset <= now {
            reset += WEEK;
        }
        Some(reset)
    }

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

    pub fn read(w: &World, now: i64, rows: &[Row]) -> Option<Reading> {
        let live = Real::live(w, now);
        let (plan, no_window) = Reading::plan_of(w);
        if let Some(real) = live {
            let window_reset = real
                .raw
                .get("window_reset")
                .and_then(Value::as_str)
                .and_then(|t| w.moment(t))
                .filter(|reset| *reset > now);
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

    pub fn week_now(w: &World, now: i64, rows: &[Row]) -> Option<(f64, i64)> {
        Reading::read(w, now, rows).map(|r| (r.used, r.week_reset))
    }
}
