// The week's figure (twin of usage/reading.ts and tenths.ts): the live numbers /usage shows (from Anthropic, kept 5 min
// in usage-live.json), else the last real reading plus what was used since (usage-anchor.json), else the calibration's
// estimate (usage-calibration.json); a refill's moment (state/usage-refill.json), where the pace line starts again; the
// live week's tenths. Times are written as the node run reads them: ISO with the zone +00:00.
use super::logs::{sum, Row};
use super::{World, HOUR, MINUTE, WEEK};
use jiff::Timestamp;
use serde_json::{json, Map, Value};

const KEPT: i64 = 5 * MINUTE; // a live reading is kept this long
const NEAR: i64 = 10 * MINUTE; // two readings this close: the % went up about halfway between them
const TOP: f64 = 0.9; // held below the next whole %: a live 37 % stays 37.0 to 37.9

/// A moment as ISO words in UTC, its fraction (six digits) only when there is one
pub fn iso(ms: i64) -> String {
    let at = Timestamp::from_millisecond(ms).unwrap_or(Timestamp::UNIX_EPOCH);
    let whole = at.strftime("%Y-%m-%dT%H:%M:%S");
    if ms.rem_euclid(1000) == 0 { format!("{whole}+00:00") } else { format!("{whole}.{:03}000+00:00", ms.rem_euclid(1000)) }
}

/// A reading of /usage's numbers as the gate takes it: its dict, its week's % and reset, its resets read (none: no 5 h window)
pub struct Real {
    raw: Map<String, Value>,
    week: f64,
    week_reset: i64,
}

pub(super) fn same_reset(a: Option<i64>, b: Option<i64>) -> bool {
    matches!((a, b), (Some(a), Some(b)) if (a - b).abs() < HOUR) // the same weekly reset, give or take its seconds
}

fn num(v: &Value) -> Option<f64> {
    v.as_f64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()))
}

/// The numbers /usage shows, from Anthropic: {window, window_reset, week, week_reset}; none when they cannot be read
fn fetched(w: &World) -> Option<Map<String, Value>> {
    let data = (w.fetch)().ok().filter(|d| !d.is_null())?;
    let (five, seven) = (data.get("five_hour").filter(|f| f.as_object().is_some_and(|o| !o.is_empty())), data.get("seven_day")?);
    let mut reading = Map::new();
    reading.insert("window".into(), five.map_or(Value::Null, |f| num(&f["utilization"]).map_or(Value::Null, |n| json!(n))));
    reading.insert("window_reset".into(), five.map_or(Value::Null, |f| f["resets_at"].clone()));
    reading.insert("week".into(), json!(num(seven.get("utilization")?)?));
    reading.insert("week_reset".into(), seven.get("resets_at")?.clone());
    reading.insert("plan".into(), (w.kind)().map_or(Value::Null, |k| json!(k)));
    reading.insert("five_hour".into(), json!(five.is_some()));
    Some(reading)
}

/// A reading's dict as the gate takes it; none when it is not one
fn real_of(w: &World, raw: &Value) -> Option<Real> {
    let raw = raw.as_object()?;
    let week_reset = w.moment(raw.get("week_reset")?.as_str().filter(|t| !t.is_empty())?)?;
    match raw.get("window_reset")? {
        Value::String(t) if !t.is_empty() && w.moment(t).is_none() => return None, // words it cannot read
        _ => {}
    }
    Some(Real { week: raw.get("week")?.as_f64()?, week_reset, raw: raw.clone() })
}

/// When the week's whole % last went up, from the `last` real reading to this one, read `now`; null with no reading
/// before, one it cannot read, or one of another week (its rises start afresh)
fn rise(w: &World, last: &Value, reading: &Map<String, Value>, now: i64) -> Value {
    let at = |v: &Value, k: &str| v[k].as_str().and_then(|t| w.moment(t));
    if !same_reset(at(last, "week_reset"), at(&Value::Object(reading.clone()), "week_reset")) {
        return Value::Null;
    }
    let (Some(was), Some(week), Some(before)) = (last["week"].as_f64(), reading.get("week").and_then(Value::as_f64), at(last, "at")) else { return Value::Null };
    let (was, week) = (was.floor(), week.floor());
    if week == was {
        return last.get("rose").cloned().unwrap_or(Value::Null);
    }
    if week < was {
        return Value::Null; // a new week, a refill, a dip
    }
    let up = if (0..=NEAR).contains(&(now - before)) { before + (now - before) / 2 } else { now };
    json!({"at": iso(up), "to": week as i64}) // a whole number, as the node run writes it
}

/// A refill (the plan's Full reset): the week's % fell to under half of the `last` real reading's (more than a point),
/// with the same reset time. Its moment goes to state/usage-refill.json, and the pace line starts again from it
fn note_refill(w: &World, reading: &Map<String, Value>, last: &Value, now: i64) {
    let (Some(week), Some(was)) = (reading.get("week").and_then(Value::as_f64), last["week"].as_f64()) else { return };
    let at = |v: &Value| v["week_reset"].as_str().and_then(|t| w.moment(t));
    if same_reset(reading.get("week_reset").and_then(|r| r.as_str()).and_then(|t| w.moment(t)), at(last)) && week < (was / 2.0).min(was - 1.0) {
        w.put(&w.state("usage-refill.json"), &json!({"at": iso(now), "week_reset": reading["week_reset"]}));
    }
}

/// The real numbers /usage shows, kept 5 min in usage-live.json (the numbers only, never the token); none when they
/// cannot be read (then the estimate is used)
pub fn live(w: &World, now: i64) -> Option<Real> {
    let file = w.usage("usage-live.json");
    if let Some(kept) = w.json(&file) {
        let age = kept["at"].as_str().and_then(|t| w.moment(t)).map(|at| now - at);
        if let Some(real) = age.filter(|a| *a < KEPT).and_then(|_| real_of(w, &kept)) {
            return Some(real);
        }
    }
    let mut kept = fetched(w)?;
    kept.insert("at".into(), json!(iso(now)));
    let last = w.json(&w.usage("usage-anchor.json")).unwrap_or(Value::Null);
    note_refill(w, &kept, &last, now); // before the anchor moves on: both compare with it
    let rose = rise(w, &last, &kept, now);
    kept.insert("rose".into(), rose);
    let kept = Value::Object(kept);
    w.put(&file, &kept);
    w.put(&w.usage("usage-anchor.json"), &kept);
    real_of(w, &kept)
}

/// The live `week` with tenths: the whole % plus `units` (what this Mac used since it went up to it) over `per_pct`, to
/// one decimal, at most x.9; as it is when it is not whole, with no rise to this whole % seen, or no calibration; and at
/// the limit (100 %) it stays 100: what runs after it is on the API credit
fn finer(week: f64, rose: &Value, units: f64, per_pct: Option<f64>) -> f64 {
    let whole = week.floor();
    let Some(per_pct) = per_pct.filter(|p| *p != 0.0) else { return week };
    if week >= 100.0 || week != whole || !rose.is_object() || rose["to"].as_f64() != Some(whole) {
        return week;
    }
    (((week + units / per_pct).min(whole + TOP)) * 10.0).round() / 10.0
}

/// A real reading's week with its tenths: what this Mac used from when its whole % went up to `until`
fn with_tenths(w: &World, reading: &Map<String, Value>, rows: &[Row], until: i64, per_pct: Option<f64>) -> f64 {
    let week = reading.get("week").and_then(Value::as_f64).unwrap_or(0.0);
    let rose = reading.get("rose").cloned().unwrap_or(Value::Null);
    let Some(since) = rose["at"].as_str().and_then(|t| w.moment(t)) else { return week };
    finer(week, &rose, sum(rows, |r| since <= r.at && r.at < until), per_pct)
}

fn per_pct(cal: &Value) -> Option<f64> {
    cal["week_per_pct"].as_f64()
}

/// The live week's % with tenths, by the calibration; its whole % with no rise seen, no calibration, or no figure in it
fn live_week(w: &World, real: &Real, now: i64, rows: &[Row]) -> f64 {
    if !real.raw.get("rose").is_some_and(|r| r.as_object().is_some_and(|o| !o.is_empty())) {
        return real.week;
    }
    let Some(per_pct) = w.json(&w.usage("usage-calibration.json")).as_ref().and_then(per_pct) else { return real.week };
    with_tenths(w, &real.raw, rows, now, Some(per_pct))
}

/// Where the pace line starts: a refill in this week (state/usage-refill.json, read each time), else the week's start
pub fn line_start(w: &World, week_reset: i64, now: i64) -> i64 {
    let refill = w.json(&w.state("usage-refill.json")).unwrap_or(Value::Null);
    let (at, reset) = (refill["at"].as_str().and_then(|t| w.moment(t)), refill["week_reset"].as_str().and_then(|t| w.moment(t)));
    match at {
        Some(at) if same_reset(reset, Some(week_reset)) && at <= now && now < week_reset => at,
        _ => week_reset - WEEK,
    }
}

/// A reading of the last real numbers plus what was used since: the week and its reset, the 5 h window (its % now and
/// its reset) only while that window is open
struct Anchored {
    week: f64,
    week_reset: i64,
    window: Option<(f64, i64)>,
    at: i64, // the moment of the last reading
}

/// When the live numbers cannot be read: the last real reading plus what was used since, in % (units since the reading /
/// units per %); none when there is no reading in this week
fn from_anchor(w: &World, rows: &[Row], cal: &Value, now: i64) -> Option<Anchored> {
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
    let after = sum(rows, |r| r.at >= at);
    let week = with_tenths(w, a, rows, at, per_pct(cal)); // the reading's tenths, then what came after it
    let more = if week >= 100.0 { 0.0 } else { after / per_pct(cal)? }; // at the limit: the API credit, not the week
    let window = a.get("window_reset").and_then(Value::as_str).and_then(|t| w.moment(t)).filter(|reset| now < *reset).and_then(|reset| {
        let per = cal["window_per_pct"].as_f64()?;
        Some((a.get("window").and_then(Value::as_f64).unwrap_or(0.0) + after / per, reset))
    });
    Some(Anchored { week: week + more, week_reset, window, at })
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

/// The plan's type and whether it has no 5 h window, from the last live answer (usage-anchor.json, which every live read
/// writes): an old file without the keys gives none and false (unknown keeps today's look)
fn plan_of(w: &World) -> (Option<String>, bool) {
    let a = w.json(&w.usage("usage-anchor.json")).unwrap_or(Value::Null);
    (a["plan"].as_str().filter(|k| !k.is_empty()).map(str::to_string), a["five_hour"] == json!(false))
}

/// The week now: live with its tenths, else the last reading plus what was used since, else the calibration's estimate
/// (after a refill, what was used since it); none with no calibration. `rows`: the last 7 days' replies (enough: the week
/// and its last reading are within them)
pub fn reading(w: &World, now: i64, rows: &[Row]) -> Option<Reading> {
    let live = live(w, now);
    let (plan, no_window) = plan_of(w); // after the live read: it may have just written the anchor
    if let Some(real) = live {
        let window_reset = real.raw.get("window_reset").and_then(Value::as_str).and_then(|t| w.moment(t));
        let window = real.raw.get("window").and_then(Value::as_f64).map(|v| if window_reset.is_some() { v } else { 0.0 });
        return Some(Reading { used: live_week(w, &real, now, rows), week: real.week, week_reset: real.week_reset, window, window_reset, source: Source::Live, read_at: None, plan, no_window });
    }
    let cal = w.json(&w.usage("usage-calibration.json"))?;
    if let Some(kept) = from_anchor(w, rows, &cal, now) {
        let (window, window_reset) = kept.window.map_or((None, None), |(p, r)| (Some(p), Some(r)));
        return Some(Reading { used: kept.week, week: kept.week, week_reset: kept.week_reset, window, window_reset, source: Source::Anchor, read_at: Some(kept.at), plan, no_window });
    }
    let week_reset = week_reset_now(w, &cal, now)?;
    let since = line_start(w, week_reset, now);
    let used = sum(rows, |r| r.at >= since) / per_pct(&cal)?;
    let window_pct = |start: i64| cal["window_per_pct"].as_f64().map(|per| sum(rows, |r| r.at >= start) / per);
    let (window, window_reset) = match window_now(w, rows, &cal, now) {
        Some((start, end)) if window_pct(start).is_some() => (window_pct(start), Some(end)),
        _ => (None, None),
    };
    Some(Reading { used, week: used, week_reset, window, window_reset, source: Source::Estimate, read_at: None, plan, no_window })
}

/// [the week's % used, its reset]; none with no calibration
pub fn week_now(w: &World, now: i64, rows: &[Row]) -> Option<(f64, i64)> {
    reading(w, now, rows).map(|r| (r.used, r.week_reset))
}
