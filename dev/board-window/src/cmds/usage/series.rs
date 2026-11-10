// The week every 15 minutes, for the devboard's chart (twin of usage/usage.ts series(), watch.ts course() and
// builds.ts): {points: [[x, y], ...] with x in % of the week's time from its start (Monday to Monday) and y in % of the
// week used; builds: the same for the runners' own sessions, at the same x; prwatch: what PR Watch's sessions used;
// extra: only in a week past 100 % (from its moment on, to now, 100 plus the use since as % of the use before it);
// from: where the pace line starts (a refill, else 0); opens: where the week's last 12 h start; days: each day's name from
// the start; start: when the week started (ISO), for the Day view's hours}.
use super::logs::{load_all, Row};
use super::logs::sum;
use super::week::{iso, line_start, same_reset, week_now};
use super::{World, DAY, HOUR, MINUTE, WEEK};
use jiff::Timestamp;
use serde_json::{json, Value};
use std::collections::HashSet;

const STEP: i64 = 15 * MINUTE; // a point every 15 minutes: a spike within an hour shows
const FREE_HOURS: i64 = 12; // no pause in the week's last 12 h: what is left is used
const BEFORE: i64 = 12 * HOUR; // a session started up to 12 h before the week may reply in it
const PR_WATCH: [&str; 2] = ["pr-watch-checkouts", "-pr-watch-jobs-review-"]; // PR Watch's own folders: its checkouts (fixes, channels) and its review jobs

/// The week's course: [moment, % of the week used], 15 minutes apart from `begin`, the last one `now` at `used`: the
/// replies' units since `begin` added up, scaled so they end at `used`
pub(super) fn course(rows: &[&Row], used: f64, begin: i64, now: i64) -> Vec<(i64, f64)> {
    let mut rs: Vec<(i64, f64)> = rows.iter().filter(|r| begin <= r.at && r.at <= now).map(|r| (r.at, r.units)).collect();
    rs.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let total: f64 = rs.iter().map(|r| r.1).sum();
    let scale = if total != 0.0 { used / total } else { 0.0 };
    let (mut points, mut spent, mut i, mut at) = (Vec::new(), 0.0, 0, begin);
    while at < now {
        while i < rs.len() && rs[i].0 <= at {
            spent += rs[i].1;
            i += 1;
        }
        points.push((at, spent * scale));
        at += STEP;
    }
    points.push((now, used));
    points
}

/// The ids of the runner sessions: the lines of `sessions/*.txt.sid` named from 12 h before `begin` on (this Mac's time)
pub(super) fn runner_ids(w: &World, begin: i64) -> HashSet<String> {
    let from = Timestamp::from_millisecond(begin - BEFORE).map(|t| t.to_zoned(w.tz.clone()).strftime("%Y%m%d-%H%M%S").to_string()).unwrap_or_default();
    let mut ids = HashSet::new();
    for entry in std::fs::read_dir(w.tools.join("sessions")).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if !name.ends_with(".txt.sid") || name.starts_with('.') || name < from {
            continue;
        }
        for line in std::fs::read_to_string(entry.path()).unwrap_or_default().lines().map(str::trim).filter(|l| !l.is_empty()) {
            ids.insert(line.to_string());
        }
    }
    ids
}

/// A log's path under the projects folder, in parts
fn parts_of<'a>(path: &'a str, root: &str) -> Vec<&'a str> {
    path.get(root.len() + 1..).unwrap_or("").split('/').collect()
}

/// Whether the log is a runner session's: its own id, or a folder on its way there (a subagent's or a workflow's log
/// beside the transcript), is one of `ids`
pub(super) fn is_runner(path: &str, root: &str, ids: &HashSet<String>) -> bool {
    parts_of(path, root).iter().skip(1).any(|p| ids.contains(p.strip_suffix(".jsonl").unwrap_or(p)))
}

/// The runners' replies and PR Watch's among `rows`
pub(super) fn parts<'a>(rows: &'a [Row], root: &str, ids: &HashSet<String>) -> (Vec<&'a Row>, Vec<&'a Row>) {
    let mine = rows.iter().filter(|r| is_runner(&r.path, root, ids)).collect();
    let theirs = rows.iter().filter(|r| !is_runner(&r.path, root, ids) && PR_WATCH.iter().any(|p| parts_of(&r.path, root)[0].contains(p))).collect();
    (mine, theirs)
}

/// What `part` used of the week from `begin` to `now`, in %: its units' share of all of `rows`' there, of `used`
pub(super) fn share(part: &[&Row], rows: &[Row], used: f64, begin: i64, now: i64) -> f64 {
    let units = |rs: &mut dyn Iterator<Item = &Row>| rs.filter(|r| begin <= r.at && r.at <= now).map(|r| r.units).sum::<f64>() + 0.0; // the sum of none is -0.0
    let total = units(&mut rows.iter());
    if total != 0.0 { used * units(&mut part.iter().copied()) / total } else { 0.0 }
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

/// When the week reached 100 % this week, from the live reading's rise (`rose.to` 100, kept by week.rs for this week's
/// reset); none before it, in another week, or when it is not between `begin` and `now`
fn full_at(w: &World, week_reset: i64, begin: i64, now: i64) -> Option<i64> {
    let live = w.json(&w.usage("usage-live.json"))?;
    let reset = w.moment(live["week_reset"].as_str()?)?;
    let rose = &live["rose"];
    if !same_reset(Some(reset), Some(week_reset)) || rose["to"].as_f64() != Some(100.0) {
        return None;
    }
    w.moment(rose["at"].as_str()?).filter(|at| begin < *at && *at < now)
}

/// The week past 100 %: the replies' units after `full` as % of those before it, added to 100, every 15 minutes to `now`
fn past_full(rows: &[Row], begin: i64, full: i64, now: i64) -> Vec<(i64, f64)> {
    let before = sum(rows, |r| begin <= r.at && r.at <= full);
    if before == 0.0 {
        return vec![];
    }
    let mut at = vec![full];
    at.extend((1..).map(|k| full + k * STEP).take_while(|t| *t < now));
    at.push(now);
    at.into_iter().map(|t| (t, 100.0 + sum(rows, |r| full < r.at && r.at <= t) / before * 100.0)).collect()
}

/// The series, or none with no numbers to draw
pub fn series(w: &World, now: i64) -> Option<Value> {
    let rows = load_all(w, now - WEEK); // as the plain run each minute, so the cache keeps the same files
    let (used, week_reset) = week_now(w, now, &rows)?;
    let (start, begin) = (week_reset - WEEK, line_start(w, week_reset, now));
    let x = |at: i64| round2((at - start) as f64 / WEEK as f64 * 100.0);
    let drawn = |walk: Vec<(i64, f64)>| -> Vec<Value> { walk.into_iter().map(|(at, y)| json!([x(at), round2(y)])).collect() };
    let root = w.projects().to_string_lossy().to_string();
    let (mine, theirs) = parts(&rows, &root, &runner_ids(w, begin));
    let (own, other) = (share(&mine, &rows, used, begin, now), share(&theirs, &rows, used, begin, now));
    let all: Vec<&Row> = rows.iter().collect();
    let full = full_at(w, week_reset, begin, now);
    let days: Vec<String> = (0..7).map(|d| Timestamp::from_millisecond(start + d * DAY).map(|t| t.to_zoned(w.tz.clone()).strftime("%a").to_string()).unwrap_or_default()).collect();
    let mut points = course(&all, if full.is_some() { 100.0 } else { used }, begin, full.unwrap_or(now));
    let mut extra = vec![];
    if let Some(full) = full {
        points.extend((1..).map(|k| full + k * STEP).take_while(|t| *t < now).chain([now]).map(|t| (t, 100.0)));
        extra = past_full(&rows, begin, full, now);
    }
    let mut series = json!({
        "points": drawn(points),
        "builds": drawn(course(&mine, own, begin, now)),
        "prwatch": drawn(course(&theirs, other, begin, now)),
        "from": x(begin),
        "opens": x(week_reset - FREE_HOURS * HOUR),
        "days": days,
        "start": iso(start),
    });
    if extra.last().is_some_and(|p| p.1 > 100.0) { // flat at 100 is no week past it
        series["extra"] = json!(drawn(extra));
    }
    Some(series)
}