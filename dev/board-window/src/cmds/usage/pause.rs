use super::falls::Falls;
use super::lines::Track;
use super::logs::Row;
use super::series::Series;
use super::{World, HOUR, WEEK};
use crate::curve::{pause_cal, shape_of, Shape};
use crate::loops::gatewait::GateWait;
use crate::reader::gateheld::GateHeld;
use crate::reader::gaterule::Gate;
use num_traits::ToPrimitive;
use serde_json::json;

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

    fn shape(g: &Gate, points: f64) -> Shape {
        Shape {
            points,
            ..shape_of(g)
        }
    }

    fn waited(
        w: &World,
        g: &Gate,
        rows: &[Row],
        used: f64,
        week_reset: i64,
        now: i64,
        points: f64,
    ) -> Option<i64> {
        let start = week_reset - WEEK;
        let (span, opens) = (
            (week_reset - start).to_f64()?,
            week_reset - Pause::FREE_HOURS * HOUR,
        );
        let (sh, drop) = (
            Pause::shape(g, points),
            points - Pause::resume_points(g, points),
        );
        let all: Vec<&Row> = rows.iter().collect();
        let mut since = None;
        for (at, y) in Series::week_walk(&all, &Falls::week_spans(w, used, week_reset, now)) {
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

    pub fn hold(w: &World, held: Option<(i64, Option<i64>)>, now: i64) {
        let file = w.state("gate-held.json");
        let Some((reset, back)) = held else {
            let _ = std::fs::remove_file(file);
            return;
        };
        let before = w
            .json(&file)
            .and_then(|v| serde_json::from_value::<GateHeld>(v).ok());
        let since = before
            .filter(|b| b.week_reset == World::iso(reset))
            .map_or_else(|| World::iso(now), |b| b.since);
        let (secs, at) = (now / 1000, back.map(|b| b / 1000 / 60 * 60 + 60));
        let look = GateWait::look_again(at, secs) * 1000;
        w.put(&file, &json!({"since": since, "week_reset": World::iso(reset), "goes_on": back.map_or(String::new(), World::iso), "next_look": World::iso(look)}));
    }

    pub fn watch(
        w: &World,
        g: &Gate,
        rows: &[Row],
        used: f64,
        week_reset: i64,
        now: i64,
        points: f64,
    ) -> (f64, f64) {
        let since = Pause::waited(w, g, rows, used, week_reset, now, points);
        (
            points,
            if since.is_some() {
                points - Pause::resume_points(g, points)
            } else {
                0.0
            },
        )
    }

    pub fn of(
        g: &Gate,
        used: f64,
        week_reset: i64,
        now: i64,
        points: f64,
        drop: f64,
        need: f64,
    ) -> Pause {
        let start = week_reset - WEEK;
        let span = week_reset - start;
        let cal =
            (now - start).to_f64().unwrap_or_default() / span.to_f64().unwrap_or_default() * 100.0;
        let (opens, sh) = (
            week_reset - Pause::FREE_HOURS * HOUR,
            Pause::shape(g, points),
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
