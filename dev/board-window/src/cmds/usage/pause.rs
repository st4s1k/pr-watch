// The pause line's gate (calendar mode; twin of usage/watch.ts): whether builds wait now (worked out again from the week's own
// course at every look; state/gate-held.json only tells the devboard) and what the gate says of the week against the line.
use super::falls::Falls;
use super::lines::Track;
use super::logs::Row;
use super::series::Series;
use super::{World, HOUR, WEEK};
use crate::curve::{pause_cal, shape_of, Shape};
use crate::reader::gaterule::Gate;
use serde_json::json;

/// What the pause line's gate says: the calendar now, in %; the week's last 12 h and where they start; when the line reaches
/// the use if nothing more is used
pub struct Pause {
    pub calendar: f64,
    pub waits: bool, // over the line and not in the last 12 h
    pub free: bool,
    pub back: Option<i64>,
    pub opens: i64,
}

impl Pause {
    pub const FREE_HOURS: i64 = 12; // no pause in the week's last 12 h: what is left is used

    /// Where builds go on after a wait, in points above the pace line: the gap under the pause points (5 by default), never
    /// under the line itself; with the resume switch off the pause line itself
    fn resume_points(g: &Gate, points: f64) -> f64 {
        if !g.resume {
            return points;
        }
        (points - g.gap.max(0.0)).max(0.0)
    }

    /// The pause line's numbers with `points` above the calendar
    fn shape(g: &Gate, points: f64) -> Shape {
        Shape { points, ..shape_of(g) }
    }

    /// Whether builds wait now, worked out again at every look from the week's own course (nothing remembered between looks):
    /// walking it forward, a wait starts where the week is over the pause line and ends where it is at or under the resume line;
    /// none in the week's last 12 h. When the wait now began; none when builds go on
    fn waited(w: &World, g: &Gate, rows: &[Row], used: f64, week_reset: i64, now: i64, points: f64) -> Option<i64> {
        let start = week_reset - WEEK;
        let (span, opens) = ((week_reset - start) as f64, week_reset - Pause::FREE_HOURS * HOUR);
        let (sh, drop) = (Pause::shape(g, points), points - Pause::resume_points(g, points));
        let all: Vec<&Row> = rows.iter().collect();
        let mut since = None;
        for (at, y) in Series::week_walk(&all, &Falls::week_spans(w, used, week_reset, now)) {
            let cal = (at - start) as f64 / span * 100.0; // as of() reads it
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

    /// What the devboard reads (state/gate-held.json): while builds wait, when the wait began and its week; removed when they go on
    pub fn hold(w: &World, week_reset: Option<i64>, since: Option<i64>) {
        match (since, week_reset) {
            (Some(since), Some(reset)) => w.put(&w.state("gate-held.json"), &json!({"since": World::iso(since), "week_reset": World::iso(reset)})),
            _ => {
                let _ = std::fs::remove_file(w.state("gate-held.json"));
            }
        }
    }

    /// The gate's look at the week for the pause line (calendar mode): whether builds wait (told to the devboard), the line a
    /// build must fit under now, in points above the pace line, and how far that line is dropped for the resume line
    pub fn watch(w: &World, g: &Gate, rows: &[Row], used: f64, week_reset: i64, now: i64, points: f64) -> (f64, f64) {
        let since = Pause::waited(w, g, rows, used, week_reset, now, points);
        Pause::hold(w, Some(week_reset), since);
        (points, if since.is_some() { points - Pause::resume_points(g, points) } else { 0.0 })
    }

    /// What the gate does now. The pace line runs from the week's start to its reset, 0 to 100 %; the pause line
    /// is curve.rs's, from 0, turning into the calendar plus `points`, less `drop` while waiting for the resume line. A build waits
    /// while the week used plus `need` (what the builds running still spend and its own cost, in %) is over that line
    pub fn of(g: &Gate, used: f64, week_reset: i64, now: i64, points: f64, drop: f64, need: f64) -> Pause {
        let start = week_reset - WEEK;
        let span = week_reset - start;
        let cal = (now - start) as f64 / span as f64 * 100.0;
        let (opens, sh) = (week_reset - Pause::FREE_HOURS * HOUR, Pause::shape(g, points));
        let over = used + need > pause_cal(&sh, cal, drop);
        let back = if over { Track::first(|at| pause_cal(&sh, Track::calendar(start, week_reset, at), drop) >= used + need, now, opens) } else { None };
        let free = now >= opens;
        Pause { calendar: cal, waits: over && !free, free, back, opens }
    }
}
