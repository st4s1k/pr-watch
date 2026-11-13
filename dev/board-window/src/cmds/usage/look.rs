// The usage gate's look at the week (twin of usage/watch.ts, and words.ts looked() and pace()): whether builds wait now
// (worked out again from the week's own course at every look; state/gate-held.json only tells the devboard), the pause
// line's gate, and in budget, rate, auto and auto (daily) mode the builds' own line (lines.rs, pieces.rs, workday.rs). What
// it gives are the numbers the old pace words held (`Pace`); figures.rs puts them in the figures.
use super::lines::{self, calendar, Track, Walk, DAY_SECS};
use super::logs::{load_all, Row};
use super::pieces::{self, Piece};
use super::falls::week_spans;
use super::series::{across, parts, runner_ids, week_walk};
use super::week::iso;
use super::workday::{average, end_hour, learned, Workday, DAYS};
use super::{World, DAY, HOUR, WEEK};
use crate::curve::{pause_cal, shape_of, Shape};
use crate::reader::gaterule::{Gate, Mode};
use serde_json::json;

pub const FREE_HOURS: i64 = 12; // no pause in the week's last 12 h: what is left is used

/// The modes that keep to the reset: no override, no free 12 h
pub fn is_auto(mode: Mode) -> bool {
    matches!(mode, Mode::Auto | Mode::AutoDaily)
}

/// Where builds go on after a wait, in points above the pace line: the gap under the pause points (5 by default), never
/// under the line itself; with the resume switch off the pause line itself
pub fn resume_points(g: &Gate, points: f64) -> f64 {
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
pub fn waited(w: &World, g: &Gate, rows: &[Row], used: f64, week_reset: i64, now: i64, points: f64) -> Option<i64> {
    let start = week_reset - WEEK;
    let (span, opens) = ((week_reset - start) as f64, week_reset - FREE_HOURS * HOUR);
    let (sh, drop) = (shape(g, points), points - resume_points(g, points));
    let all: Vec<&Row> = rows.iter().collect();
    let mut since = None;
    for (at, y) in week_walk(&all, &week_spans(w, used, week_reset, now)) {
        let cal = (at - start) as f64 / span * 100.0; // as gate() reads it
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
        (Some(since), Some(reset)) => w.put(&w.state("gate-held.json"), &json!({"since": iso(since), "week_reset": iso(reset)})),
        _ => {
            let _ = std::fs::remove_file(w.state("gate-held.json"));
        }
    }
}

/// The gate's look at the week for the pause line (calendar mode): whether builds wait (told to the devboard), the line a
/// build must fit under now, in points above the pace line, and how far that line is dropped for the resume line
pub fn watch(w: &World, g: &Gate, rows: &[Row], used: f64, week_reset: i64, now: i64, points: f64) -> (f64, f64) {
    let since = waited(w, g, rows, used, week_reset, now, points);
    hold(w, Some(week_reset), since);
    (points, if since.is_some() { points - resume_points(g, points) } else { 0.0 })
}

/// The builds' own use of the week now, in %, and their course from the week's start
fn builds_now(w: &World, rows: &[Row], used: f64, week_reset: i64, now: i64) -> (f64, Walk) {
    let start = week_reset - WEEK;
    let (mine, _) = parts(rows, &w.projects().to_string_lossy(), &runner_ids(w, start));
    let walk = across(&mine, rows, &week_spans(w, used, week_reset, now));
    (walk.last().map_or(0.0, |p| p.1), walk)
}

/// Your average work day and weekend day (% of the week) and usual end of day (hours), worked out once a day from the last 28 days' logs
/// (usage/usage-workday.json); the default work day and 18:00 before they can be (no calibration, no logs)
pub fn work_day(w: &World, now: i64) -> Workday {
    let file = w.usage("usage-workday.json");
    let today = jiff::Timestamp::from_millisecond(now).map(|t| t.to_zoned(w.tz.clone()).strftime("%Y-%m-%d").to_string()).unwrap_or_default();
    let compute = || {
        let root = w.projects().to_string_lossy().to_string();
        let ids = runner_ids(w, now - DAYS * DAY);
        let rows = load_all(w, now - (DAYS + 1) * DAY);
        let per_pct = w.json(&w.usage("usage-calibration.json")).and_then(|c| c["week_per_pct"].as_f64()).filter(|p| *p != 0.0);
        let mean = |weekend| per_pct.and_then(|p| average(&rows, &root, &ids, p, weekend, now, &w.tz));
        (mean(false), mean(true), end_hour(&rows, &root, &ids, now, &w.tz))
    };
    let (day, weekend, end) = learned(&today, w.json(&file).as_ref(), compute, |v| w.put(&file, &v));
    let keep = Gate::default().keep_day; // before they are learned
    Workday { day: day.unwrap_or(keep), weekend: weekend.unwrap_or(keep), end }
}

/// Where the builds' wait stops: the week's last 12 h, but never in auto or auto (daily) (they keep to the reset)
pub fn builds_opens(mode: Mode, week_reset: i64) -> i64 {
    if is_auto(mode) { week_reset } else { week_reset - FREE_HOURS * HOUR }
}

/// Where the week may go for the builds, %: 100, auto (daily) less the share kept for you
pub fn top_of(mode: Mode, g: &Gate, now: i64, reset: i64, work: Option<Workday>, tz: &jiff::tz::TimeZone) -> f64 {
    if mode == Mode::AutoDaily { 100.0 - lines::kept(g, mode, now, reset, work, tz) } else { 100.0 }
}

/// The gate's look in budget, rate, auto and auto (daily) mode: whether the builds wait, from their own course (told to the
/// devboard), the builds' own use now, their line now and, in auto (daily), the work day and end it keeps. Auto (daily)'s
/// pieces are kept in state/gate-pieces.json when one is new
pub fn watch_builds(w: &World, g: &Gate, rows: &[Row], used: f64, week_reset: i64, now: i64) -> (f64, Track, Option<Workday>, Option<f64>) {
    let mode = g.mode;
    let (own, walk) = builds_now(w, rows, used, week_reset, now);
    let start = week_reset - WEEK;
    let daily = mode == Mode::AutoDaily;
    let all: Vec<&Row> = rows.iter().collect();
    let week = if daily { week_walk(&all, &week_spans(w, used, week_reset, now)) } else { vec![] };
    let work = daily.then(|| work_day(w, now));
    let mut made: Vec<Piece> = vec![];
    if let Some(k) = work {
        let file = w.state("gate-pieces.json");
        let saved = pieces::load(w, w.json(&file).as_ref(), week_reset);
        made = pieces::update(g, &saved, &walk, &week, now, week_reset, k, &w.tz);
        if !pieces::same(&made, &saved) {
            w.put(&file, &pieces::text(week_reset, &made, &w.tz));
        }
    }
    let line_for = if daily { pieces::line_for(&made, week_reset, &w.tz) } else { lines::line_maker(mode, g, &walk, start, week_reset, &week, None, &w.tz) };
    hold(w, Some(week_reset), lines::waited(&walk, &*line_for, builds_opens(mode, week_reset)));
    let today = lines::day_start(now, week_reset, &w.tz);
    let day_from = made.iter().find(|p| p.at >= today).map(|p| p.y0); // where the day's builds began
    (own, line_for(now), work, day_from)
}

/// What the pause line's gate says: the calendar now, in %; the week's last 12 h and where they start; when the line reaches
/// the use if nothing more is used
pub struct Pause {
    pub calendar: f64,
    pub waits: bool, // over the line and not in the last 12 h
    pub free: bool,
    pub back: Option<i64>,
    pub opens: i64,
}

/// What the gate does now. The pace line runs from the week's start to its reset, 0 to 100 %; the pause line
/// is curve.rs's, from 0, turning into the calendar plus `points`, less `drop` while waiting for the resume line. A build waits
/// while the week used plus `need` (what the builds running still spend and its own cost, in %) is over that line
pub fn gate(g: &Gate, used: f64, week_reset: i64, now: i64, points: f64, drop: f64, need: f64) -> Pause {
    let start = week_reset - WEEK;
    let span = week_reset - start;
    let cal = (now - start) as f64 / span as f64 * 100.0;
    let (opens, sh) = (week_reset - FREE_HOURS * HOUR, shape(g, points));
    let over = used + need > pause_cal(&sh, cal, drop);
    let back = if over { lines::first(|at| pause_cal(&sh, calendar(start, week_reset, at), drop) >= used + need, now, opens) } else { None };
    let free = now >= opens;
    Pause { calendar: cal, waits: over && !free, free, back, opens }
}

/// The builds' own look: the mode, their use now, their line now, the gate's rule and the work day
pub struct Builds<'a> {
    pub mode: Mode,
    pub own: f64,
    pub track: Track,
    pub g: &'a Gate,
    pub work: Option<Workday>,
    pub day_from: Option<f64>, // auto (daily): the builds' use where today's first piece began
}

/// The pace words' numbers: the week against the pace line, the gate's times and the builds' own use
#[derive(Default, Debug)]
pub struct Pace {
    pub calendar: f64,
    pub pace: String,
    pub back: Option<i64>,
    pub opens: Option<i64>,
    pub free: bool,
    pub builds: Option<f64>,
    pub from: Option<f64>,
    pub allowed: Option<f64>,
    pub day: Option<f64>,
    pub day_rate: Option<f64>,
    pub no_limit: bool, // auto: the builds are free from the free moment on
}

/// A number to one decimal as Python rounds it
pub fn r1(x: f64) -> f64 {
    format!("{x:.1}").parse().unwrap_or(x)
}

/// The week against the line in words: "on pace" (under 0.1 %), "2.3 % ahead" or "3.0 % to spare"; the two numbers shown, one
/// decimal each, taken apart (the maintainer, 2026-10-20), so what is said adds up
pub fn side(used: f64, cal: f64) -> String {
    let gap = r1(r1(used) - r1(cal));
    if gap.abs() < 0.1 { "on pace".to_string() } else { format!("{:.1} % {}", gap.abs(), if gap > 0.0 { "ahead" } else { "to spare" }) }
}

/// The week's use against the pace line, then the gate's times (words.ts pace()). `drop`: how far the pause line is dropped
/// while waiting for the resume line (calendar mode); `builds`: the builds' own use against their line
pub fn pace_fields(w: &World, g: &Gate, used: f64, week_reset: i64, now: i64, points: f64, builds: Option<&Builds>, drop: f64) -> Pace {
    let gt = gate(g, used, week_reset, now, points, drop, 0.0);
    let mut p = Pace { calendar: r1(gt.calendar), pace: side(used, gt.calendar), back: gt.back, opens: Some(gt.opens), free: gt.free, ..Pace::default() };
    let Some(b) = builds else { return p };
    let autos = is_auto(b.mode);
    let top = top_of(b.mode, b.g, now, week_reset, b.work, &w.tz);
    let bg = lines::gate(b.own, used, &b.track, now, if autos { week_reset } else { gt.opens }, 0.0, top);
    let (y0, per_sec) = match &b.track {
        Track::Line(l) => (l.y0, l.per_sec),
        Track::Curve(_) => (0.0, 0.0),
    };
    if b.mode == Mode::AutoDaily {
        let from = b.day_from.unwrap_or(y0); // a day's numbers, though pace pieces come each hour
        (p.builds, p.from, p.allowed) = (Some(r1(b.own - from)), Some(r1(from)), Some(r1(bg.line - from)));
    } else {
        p.builds = Some(r1(b.own));
        if matches!(b.mode, Mode::Auto | Mode::Rate) {
            p.allowed = Some(r1(bg.line)); // the curve or the rate's line now
            p.no_limit = b.mode == Mode::Auto && matches!(&b.track, Track::Curve(c) if c.free.is_some_and(|f| now >= f));
        }
    }
    if b.mode == Mode::AutoDaily {
        (p.day, p.day_rate) = (b.work.map(|k| r1(k.day)), Some(r1(per_sec * DAY_SECS)));
    }
    p.back = bg.back;
    if autos {
        (p.opens, p.free) = (None, false); // no pause to speak of: they keep to the reset
    }
    p
}

/// The gate's look by its mode and the numbers of the pace words with it: the calendar's watch() sets the devboard's held
/// word; budget, rate, auto and auto (daily) look at the builds' own line; whole, workdays and share hold nothing here
pub fn looked(w: &World, g: &Gate, rows: &[Row], used: f64, week_reset: i64, now: i64) -> Pace {
    let points = g.points;
    match g.mode {
        Mode::Calendar => {
            let (p, drop) = watch(w, g, rows, used, week_reset, now, points);
            pace_fields(w, g, used, week_reset, now, p, None, drop)
        }
        Mode::Budget | Mode::Rate | Mode::Auto | Mode::AutoDaily => {
            let (own, track, work, day_from) = watch_builds(w, g, rows, used, week_reset, now);
            pace_fields(w, &Gate::default(), used, week_reset, now, points, Some(&Builds { mode: g.mode, own, track, g, work, day_from }), 0.0)
        }
        Mode::Whole | Mode::Workdays | Mode::Share => {
            hold(w, None, None);
            pace_fields(w, &Gate::default(), used, week_reset, now, 0.0, None, 0.0)
        }
    }
}

/// A time as the pace words say it, this Mac's time: "Thu 14:20"
pub fn said(w: &World, at: i64, pattern: &str) -> String {
    jiff::Timestamp::from_millisecond(at).map(|t| t.to_zoned(w.tz.clone()).strftime(pattern).to_string()).unwrap_or_default()
}
