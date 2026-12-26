use super::falls::Falls;
use super::lines::{Line, Track};
use super::logs::Row;
use super::series::Series;
use super::week::WeekAt;
use super::{World, HOUR, WEEK};
use crate::curve::{pause_cal, shape_of, Shape};
use crate::loops::gatewait::GateWait;
use crate::reader::gateheld::GateHeld;
use crate::reader::gaterule::Gate;
use crate::reader::sources::Step;
use num_traits::ToPrimitive;
use serde_json::{json, Value};

pub type Judged = (Step, Option<(i64, Option<i64>)>);

pub struct Pause {
    pub calendar: f64,
    pub waits: bool,
    pub free: bool,
    pub back: Option<i64>,
    pub opens: i64,
}

impl Pause {
    pub const FREE_HOURS: i64 = 12;

    fn resume_points(g: &Gate, points: f64) -> f64 {
        if !g.resume {
            return points;
        }
        (points - g.gap.max(0.0)).max(0.0)
    }

    fn shape(g: &Gate, points: f64, follow: Option<[f64; 2]>, now: i64) -> Shape {
        Shape {
            points,
            follow,
            ..shape_of(g, now)
        }
    }

    fn drop_of(g: &Gate, points: f64) -> f64 {
        if g.follow_line {
            return if g.resume { g.gap.max(0.0) } else { 0.0 };
        }
        points - Pause::resume_points(g, points)
    }

    pub(super) fn walk(
        w: &World,
        rows: &[Row],
        used: f64,
        week_reset: i64,
        now: i64,
    ) -> Vec<(i64, f64)> {
        let all: Vec<&Row> = rows.iter().collect();
        Series::week_walk(&all, &Falls::week_spans(w, used, week_reset, now))
    }

    fn latest_fall(walk: &[(i64, f64)], from: i64, to: i64) -> Option<(i64, f64)> {
        let mut peak = 0.0_f64;
        let mut found = None;
        for &(t, y) in walk {
            if t > to {
                break;
            }
            if Falls::fell(peak, y) {
                peak = y;
                if t >= from {
                    found = Some((t, y));
                }
            } else if y > peak {
                peak = y;
            }
        }
        found
    }

    fn anchor_at(w: &World, walk: &[(i64, f64)], week_reset: i64, at: i64) -> [f64; 2] {
        let day = Line::day_start(at, week_reset, &w.tz);
        if let Some((t, y)) = Pause::latest_fall(walk, day, at) {
            return [Track::calendar(week_reset - WEEK, week_reset, t), y];
        }
        let y0 = walk
            .iter()
            .rev()
            .find(|(t, _)| *t <= day)
            .or(walk.first())
            .map_or(0.0, |p| p.1);
        [Track::calendar(week_reset - WEEK, week_reset, day), y0]
    }

    pub fn anchor(
        w: &World,
        g: &Gate,
        walk: &[(i64, f64)],
        week_reset: i64,
        now: i64,
    ) -> Option<[f64; 2]> {
        g.follow_line
            .then(|| Pause::anchor_at(w, walk, week_reset, now))
    }

    fn waited(
        w: &World,
        g: &Gate,
        walk: &[(i64, f64)],
        week_reset: i64,
        points: f64,
    ) -> Option<i64> {
        let start = week_reset - WEEK;
        let (span, opens) = (
            (week_reset - start).to_f64()?,
            week_reset - Pause::FREE_HOURS * HOUR,
        );
        let drop = Pause::drop_of(g, points);
        let mut since = None;
        let mut peak = 0.0_f64;
        for (i, &(at, y)) in walk.iter().enumerate() {
            if Falls::fell(peak, y) {
                peak = y;
                since = None;
            } else if y > peak {
                peak = y;
            }
            let follow = g
                .follow_line
                .then(|| Pause::anchor_at(w, &walk[..=i], week_reset, at));
            let sh = Pause::shape(g, points, follow, at);
            let cal = (at - start).to_f64()? / span * 100.0;
            if at >= opens {
                since = None;
            } else if since.is_none() && y > pause_cal(&sh, cal, 0.0) {
                since = Some(at);
            } else if since.is_some() && y <= pause_cal(&sh, cal, drop) {
                since = None;
            }
        }
        since
    }

    fn held_value(before: Option<GateHeld>, reset: i64, back: Option<i64>, now: i64) -> Value {
        let since = before
            .filter(|b| b.week_reset == World::iso(reset))
            .map_or_else(|| World::iso(now), |b| b.since);
        let (secs, at) = (now / 1000, back.map(|b| b / 1000 / 60 * 60 + 60));
        let look = GateWait::look_again(at, secs) * 1000;
        json!({"since": since, "week_reset": World::iso(reset), "goes_on": back.map_or(String::new(), World::iso), "next_look": World::iso(look)})
    }

    fn before(value: Option<&Value>) -> Option<GateHeld> {
        value.and_then(|v| serde_json::from_value::<GateHeld>(v.clone()).ok())
    }

    pub fn hold(w: &World, held: Option<(i64, Option<i64>)>, now: i64) {
        let file = w.state("gate-held.json");
        let Some((reset, back)) = held else {
            let _ = std::fs::remove_file(file);
            return;
        };
        let before = Pause::before(w.json(&file).as_ref());
        w.put(&file, &Pause::held_value(before, reset, back, now));
    }

    pub fn clear_pools(w: &World) {
        let _ = std::fs::remove_file(w.state("gate-pools.json"));
    }

    pub fn pools(w: &World, judged: &[Judged], now: i64) {
        let file = w.state("gate-pools.json");
        let before = w.json(&file);
        let mut out = before
            .as_ref()
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        for &(pool, held) in judged {
            let key = pool.word().to_string();
            let Some((reset, back)) = held else {
                out.remove(&key);
                continue;
            };
            let was = Pause::before(out.get(&key));
            out.insert(key, Pause::held_value(was, reset, back, now));
        }
        if out.is_empty() {
            let _ = std::fs::remove_file(file);
        } else {
            w.put(&file, &Value::Object(out));
        }
    }

    pub fn watch(
        w: &World,
        g: &Gate,
        walk: &[(i64, f64)],
        week_reset: i64,
        points: f64,
    ) -> (f64, f64) {
        let since = Pause::waited(w, g, walk, week_reset, points);
        (
            points,
            if since.is_some() {
                Pause::drop_of(g, points)
            } else {
                0.0
            },
        )
    }

    pub fn of(
        g: &Gate,
        WeekAt {
            used,
            reset: week_reset,
            now,
        }: WeekAt,
        points: f64,
        drop: f64,
        need: f64,
        follow: Option<[f64; 2]>,
    ) -> Pause {
        let start = week_reset - WEEK;
        let span = week_reset - start;
        let cal =
            (now - start).to_f64().unwrap_or_default() / span.to_f64().unwrap_or_default() * 100.0;
        let (opens, sh) = (
            week_reset - Pause::FREE_HOURS * HOUR,
            Pause::shape(g, points, follow, now),
        );
        let over = used + need > pause_cal(&sh, cal, drop);
        let back = if over {
            Track::first(
                |at| pause_cal(&sh, Track::calendar(start, week_reset, at), drop) >= used + need,
                now,
                opens,
            )
        } else {
            None
        };
        let free = now >= opens;
        Pause {
            calendar: cal,
            waits: over && !free,
            free,
            back,
            opens,
        }
    }
}
