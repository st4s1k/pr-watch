// Each day the week chart offers, as the Day view draws it (the terminal board's dayview.ts offered and dayOf, and
// dayscale.ts, gone with it). A day of the week, the one that holds now or a past one picked on the week chart (the maintainer,
// 2026-10-21: "I want to be able to hover on a day of the week, and zoom in on day view for that day"), from the reset's
// hour to the same hour next day; its height from 0 at the day's first hour (its own use, not a slice of the week: the
// maintainer, 2026-10-21, frames 9-11: "all looks good") up to the day's use, or the highest point of today's zig-zag,
// room and ring. Only what the window reads is made. x in % of the week's time, y in % of the week used.
use crate::budget::{budget_plan, Plan};
use crate::clock::Clock;
use crate::curve::{cal_at, HOUR, WEEK_MS};
use crate::daywho::{allowed_day, day_who};
use crate::gate::At;
use crate::keepsteps::{keep_steps, steps_in};
use crate::limits::Limits;
use crate::paths::Paths;
use crate::read::points;
use crate::reader::series::WeekSeries;
use crate::reader::usage::Usage;
use crate::zigzag::{week_path, Zig};
use jiff::tz::TimeZone;
use jiff::Timestamp;
use serde_json::{json, Value};

const HOUR_MS: i64 = 3600 * 1000;
const DAY: f64 = 24.0 * HOUR; // a day, in % of the week

/// A day of the week: its first hour and the next day's, in % of the week, and its first hour in ms
#[derive(Clone, Copy)]
struct DayAt {
    from: f64,
    to: f64,
    start: i64,
}

/// The reset's hour of the week that started at `start` (ms): the week's start to the nearest hour of this Mac's clock,
/// and where that is in % of the week
fn first_hour(start: i64, tz: &TimeZone) -> Option<(i64, f64)> {
    let at = Timestamp::from_millisecond(start)
        .ok()?
        .to_zoned(tz.clone());
    let past = (i64::from(at.minute()) * 60 + i64::from(at.second())) * 1000
        + i64::from(at.subsec_nanosecond() / 1_000_000);
    let first = start - past + if past >= HOUR_MS / 2 { HOUR_MS } else { 0 };
    Some((first, (first - start) as f64 / WEEK_MS * 100.0))
}

/// The week's day number `d` (0 to 6): from the reset's hour to the same hour next day
fn day_at(start: i64, d: i64, tz: &TimeZone) -> Option<DayAt> {
    let (first, off) = first_hour(start, tz)?;
    Some(DayAt {
        from: off + d as f64 * DAY,
        to: off + (d + 1) as f64 * DAY,
        start: first + d * 24 * HOUR_MS,
    })
}

fn day_number(start: i64, x: f64, tz: &TimeZone) -> Option<i64> {
    let (_, off) = first_hour(start, tz)?;
    Some((((x - off) / DAY).floor() as i64).clamp(0, 6))
}

/// The days the week chart offers: the week's first to the one that holds now (a day after now is not offered); none
/// that ended before `first` (where the used course starts)
fn days_offered(start: i64, now_x: f64, first: f64, tz: &TimeZone) -> Vec<DayAt> {
    let n = day_number(start, now_x, tz).unwrap_or(-1);
    (0..=n)
        .filter_map(|d| day_at(start, d, tz))
        .filter(|d| d.to > first)
        .collect()
}

/// What every day of one week reads from
struct Week<'a> {
    s: &'a WeekSeries,
    pts: Vec<At>,
    start: i64,
    zig: Option<Zig>,
    over: bool, // builds wait now, or the week ran out
    plan: Option<Plan>,
    room: &'a Value,
    keep: Option<Vec<crate::keepsteps::Step>>,
    limits: Value, // the picked mode's limits (limits.rs)
    tz: &'a TimeZone,
}

fn lower(by: f64) -> impl Fn(&At) -> At {
    move |p| [p[0], p[1] - by]
}

/// The builds' line and use within the day, from the week's start on, lowered by their use at the day's first
/// hour; none outside the modes with a line of their own
fn builds_in(w: &Week, from: f64, to: f64, today: bool) -> Value {
    let Some(plan) = &w.plan else {
        return Value::Null;
    };
    let a = from.max(0.0);
    if a >= to {
        return Value::Null;
    }
    let all = w.s.builds.clone();
    let base = if all.is_empty() {
        0.0
    } else {
        Paths(&all).height_at(from)
    };
    let used = Paths(&Paths(&all).in_day(from)).up_to(to);
    let dot = if today {
        plan.dot
    } else {
        used.last().copied().unwrap_or(plan.dot)
    };
    let down = lower(base);
    let line: Vec<Vec<At>> = plan
        .line
        .iter()
        .map(|piece| Paths(piece).cut(a, to))
        .filter(|piece| !piece.is_empty())
        .map(|piece| piece.iter().map(&down).collect())
        .collect();
    json!({ "line": line, "used": used.iter().map(&down).collect::<Vec<_>>(), "dot": down(&dot) })
}

/// The week's limit line `key` ("pause", "go_on") within the day, from `a`, lowered by the day's `base`; null when the
/// mode has none or it is not in the day
fn line_in(w: &Week, key: &str, a: f64, to: f64, base: f64) -> Value {
    let cut = Paths(&points(&w.limits[key])).cut(a, to);
    if cut.is_empty() {
        Value::Null
    } else {
        json!(cut.iter().map(lower(base)).collect::<Vec<_>>())
    }
}

/// Where the calendar climbs to the day's base: null when it starts at or above it, "never" when that is past the day's end
pub fn calendar_up(s_from: f64, a: f64, to: f64, base: f64) -> Value {
    if cal_at(s_from, a) >= base {
        return Value::Null;
    }
    let x = s_from + base * (100.0 - s_from) / 100.0;
    if x >= to {
        json!("never")
    } else {
        json!(x)
    }
}

/// A day as the chart draws it, with the gate's room at now when there is one. `pick`: a day's first hour in ms; a day of
/// this week before today's gives that day (its use cut at its end; no zig-zag or room), anything else gives today
fn day_of(w: &Week, pick: i64) -> Option<Value> {
    let now = *w.pts.last()?;
    let current = day_at(w.start, day_number(w.start, now[0], w.tz)?, w.tz)?;
    let past = if pick < current.start {
        days_offered(w.start, now[0], w.pts.first()?[0], w.tz)
            .into_iter()
            .find(|d| d.start == pick)
    } else {
        None
    };
    let today = past.is_none();
    let DayAt {
        from,
        to,
        start: first,
    } = past.unwrap_or(current);
    let z = w.zig.as_ref().filter(|_| today);
    let over = today && w.over;
    let used = Paths(&Paths(&w.pts).in_day(from)).up_to(to);
    let met = z.filter(|_| !over).and_then(|z| z.meets.or(z.out)); // its first pause, else where it runs out
    let cross = z
        .zip(met)
        .filter(|(_, m)| *m <= to)
        .and_then(|(z, m)| z.path.iter().find(|p| p[0] == m).copied());
    let a = from.max(0.0); // the day, from the week's start on
    let zig = if today {
        Paths(&z.map_or_else(|| vec![now], |z| z.path.clone())).up_to(to)
    } else {
        vec![]
    };
    let here = w.room.is_object().then_some(w.room).filter(|_| today);
    let spend = here.map_or(0.0, |r| {
        r["running"].as_f64().unwrap_or(0.0) + r["cost"].as_f64().unwrap_or(0.0)
    });
    let ring = here
        .and_then(|r| Limits::ring(r, w.start, now[1]))
        .filter(|g| g[0] <= to);
    let base = Paths(&w.pts).height_at(from);
    let down = lower(base);
    let used_down: Vec<At> = used.iter().map(&down).collect();
    let extra_down: Vec<At> = Paths(&w.s.extra).cut(a, to).iter().map(&down).collect(); // the week's extra line, cut to the day
    let (zig, cross, ring) = (
        zig.iter().map(&down).collect::<Vec<_>>(),
        cross.as_ref().map(&down),
        ring.as_ref().map(&down),
    );
    let low = used_down.iter().map(|p| p[1]).fold(0.0, f64::min); // the lowest height of the day, from its start
    let floor = crate::dayscale::DayScale::floor(base, low);
    let top = used_down.last().map_or(0.0, |p| p[1]) + spend;
    let high = [1.0, top]
        .into_iter()
        .chain(
            used_down
                .iter()
                .chain(&zig)
                .chain(&extra_down)
                .map(|p| p[1]),
        )
        .chain(cross.map(|p| p[1]))
        .chain(ring.map(|p| p[1]))
        .fold(f64::NEG_INFINITY, f64::max);
    let keep = w.keep.as_ref().map(|k| {
        steps_in(k, from, to)
            .iter()
            .map(|st| json!({ "from": st.from, "to": st.to, "y": st.y - base }))
            .collect::<Vec<_>>()
    });
    Some(json!({
        "today": today, "from": from, "to": to, "start": first, "high": high, "base": base, "floor": floor, "used": used_down, "extra": extra_down,
        "calendar": [down(&[a, cal_at(0.0, a)]), down(&[to, cal_at(0.0, to)])],
        "calendar_up": calendar_up(0.0, a, to, base),
        "cross": cross, "zig": zig, "room": here.cloned().unwrap_or(Value::Null), "ring": ring, "keep": keep,
        "pause": line_in(w, "pause", a, to, base), "go_on": line_in(w, "go_on", a, to, base),
        "builds": builds_in(w, from, to, today), "who": day_who(w.s, from, to, floor),
        "allowed": [[from, 0.0], [to, allowed_day(base, from, to)]],
    }))
}

/// The days of the week the chart offers, each as the Day view draws it (null when it cannot be); none before the series
/// says when the week started
pub fn days(u: &Usage, room: &Value, tz: &TimeZone) -> Value {
    let Some(s) = u.series() else {
        return json!([]);
    };
    let pts = s.points.clone();
    let (Some(start), Some(last), Some(first)) =
        (Clock::iso(&s.start, tz), pts.last(), pts.first())
    else {
        return json!([]);
    };
    let (last, first) = (last[0], first[0]);
    let zig = week_path(u, room, tz);
    let over = pts.last().is_some_and(|p| p[1] >= 100.0) || zig.as_ref().is_some_and(|z| z.waits);
    let offered = days_offered(start, last, first, tz);
    let week = Week {
        s,
        pts,
        start,
        zig,
        over,
        plan: budget_plan(u, room, tz),
        room,
        keep: keep_steps(u, tz),
        limits: Limits::limits(u, room, tz),
        tz,
    };
    Value::Array(
        offered
            .iter()
            .map(|d| day_of(&week, d.start).unwrap_or(Value::Null))
            .collect(),
    )
}
