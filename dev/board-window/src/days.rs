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
use crate::whole::Whole;
use crate::zigzag::{week_path, Zig};
use jiff::tz::TimeZone;
use jiff::Timestamp;
use num_traits::ToPrimitive;
use serde_json::{json, Value};

const HOUR_MS: i64 = 3600 * 1000;
const DAY: f64 = 24.0 * HOUR;

#[derive(Clone, Copy)]
struct DayAt {
    from: f64,
    to: f64,
    start: i64,
}

fn first_hour(start: i64, tz: &TimeZone) -> Option<(i64, f64)> {
    let at = Timestamp::from_millisecond(start)
        .ok()?
        .to_zoned(tz.clone());
    let past = (i64::from(at.minute()) * 60 + i64::from(at.second())) * 1000
        + i64::from(at.subsec_nanosecond() / 1_000_000);
    let first = start - past + if past >= HOUR_MS / 2 { HOUR_MS } else { 0 };
    Some((first, (first - start).to_f64()? / WEEK_MS * 100.0))
}

fn day_at(start: i64, d: i64, tz: &TimeZone) -> Option<DayAt> {
    let (first, off) = first_hour(start, tz)?;
    Some(DayAt {
        from: off + d.to_f64()? * DAY,
        to: off + (d + 1).to_f64()? * DAY,
        start: first + d * 24 * HOUR_MS,
    })
}

fn day_number(start: i64, x: f64, tz: &TimeZone) -> Option<i64> {
    let (_, off) = first_hour(start, tz)?;
    Some(Whole::of(((x - off) / DAY).floor()).clamp(0, 6))
}

fn days_offered(start: i64, now_x: f64, first: f64, tz: &TimeZone) -> Vec<DayAt> {
    let n = day_number(start, now_x, tz).unwrap_or(-1);
    (0..=n)
        .filter_map(|d| day_at(start, d, tz))
        .filter(|d| d.to > first)
        .collect()
}

struct Week<'a> {
    s: &'a WeekSeries,
    pts: Vec<At>,
    start: i64,
    zig: Option<Zig>,
    over: bool,
    plan: Option<Plan>,
    room: &'a Value,
    keep: Option<Vec<crate::keepsteps::Step>>,
    limits: Value,
    tz: &'a TimeZone,
}

fn lower(by: f64) -> impl Fn(&At) -> At {
    move |p| [p[0], p[1] - by]
}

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

fn line_in(w: &Week, key: &str, a: f64, to: f64, base: f64) -> Value {
    let cut = Paths(&points(&w.limits[key])).cut(a, to);
    if cut.is_empty() {
        Value::Null
    } else {
        json!(cut.iter().map(lower(base)).collect::<Vec<_>>())
    }
}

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
    let met = z.filter(|_| !over).and_then(|z| z.meets.or(z.out));
    let cross = z
        .zip(met)
        .filter(|(_, m)| *m <= to)
        .and_then(|(z, m)| z.path.iter().find(|p| p[0] == m).copied());
    let a = from.max(0.0);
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
    let extra_down: Vec<At> = Paths(&w.s.extra).cut(a, to).iter().map(&down).collect();
    let (zig, cross, ring) = (
        zig.iter().map(&down).collect::<Vec<_>>(),
        cross.as_ref().map(&down),
        ring.as_ref().map(&down),
    );
    let low = used_down.iter().map(|p| p[1]).fold(0.0, f64::min);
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
