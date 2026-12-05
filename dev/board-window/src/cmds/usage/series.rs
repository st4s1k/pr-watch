use super::extra::Extra;
use super::falls::{Falls, Span};
use super::logs::{Logs, Row};
use super::pause::Pause;
use super::runners::Runners;
use super::week::Reading;
use super::{World, DAY, HOUR, MINUTE, WEEK};
use jiff::Timestamp;
use num_traits::ToPrimitive;
use serde_json::{json, Value};

const STEP: i64 = 15 * MINUTE;

pub struct Series;

impl Series {
    pub(super) fn course(rows: &[&Row], used: f64, begin: i64, now: i64) -> Vec<(i64, f64)> {
        let mut rs: Vec<(i64, f64)> = rows
            .iter()
            .filter(|r| begin <= r.at && r.at <= now)
            .map(|r| (r.at, r.units))
            .collect();
        rs.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        let total: f64 = rs.iter().map(|r| r.1).sum();
        let scale = if total == 0.0 { 0.0 } else { used / total };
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

    pub(super) fn week_walk(all: &[&Row], spans: &[Span]) -> Vec<(i64, f64)> {
        spans
            .iter()
            .flat_map(|s| {
                Series::course(all, s.top - s.base, s.from, s.to)
                    .into_iter()
                    .map(move |(at, y)| (at, y + s.base))
            })
            .collect()
    }

    pub(super) fn across(part: &[&Row], all: &[Row], spans: &[Span]) -> Vec<(i64, f64)> {
        let (mut walk, mut level) = (vec![], 0.0);
        for s in spans {
            level *= s.keep;
            let rise = Series::share(part, all, s.top - s.base, s.from, s.to);
            walk.extend(
                Series::course(part, rise, s.from, s.to)
                    .into_iter()
                    .map(|(at, y)| (at, y + level)),
            );
            level += rise;
        }
        walk
    }

    pub(super) fn share(part: &[&Row], rows: &[Row], used: f64, begin: i64, now: i64) -> f64 {
        let units = |rs: &mut dyn Iterator<Item = &Row>| {
            rs.filter(|r| begin <= r.at && r.at <= now)
                .map(|r| r.units)
                .sum::<f64>()
                + 0.0
        };
        let total = units(&mut rows.iter());
        if total == 0.0 {
            0.0
        } else {
            used * units(&mut part.iter().copied()) / total
        }
    }

    fn round2(v: f64) -> f64 {
        (v * 100.0).round() / 100.0
    }

    fn full_at(w: &World, week_reset: i64, begin: i64, now: i64) -> Option<i64> {
        let live = w.json(&w.usage("usage-live.json"))?;
        let reset = w.moment(live["week_reset"].as_str()?)?;
        let rose = &live["rose"];
        if !Reading::same_reset(Some(reset), Some(week_reset)) || rose["to"].as_f64() != Some(100.0)
        {
            return None;
        }
        w.moment(rose["at"].as_str()?)
            .filter(|at| begin < *at && *at < now)
    }

    fn past_full(rows: &[Row], begin: i64, full: i64, now: i64, points: f64) -> Vec<(i64, f64)> {
        let before = Row::sum(rows, |r| begin <= r.at && r.at <= full);
        if before == 0.0 {
            return vec![];
        }
        let mut at = vec![full];
        at.extend((1..).map(|k| full + k * STEP).take_while(|t| *t < now));
        at.push(now);
        at.into_iter()
            .map(|t| {
                (
                    t,
                    100.0 + Row::sum(rows, |r| full < r.at && r.at <= t) / before * points,
                )
            })
            .collect()
    }

    pub fn read(w: &World, now: i64) -> Option<Value> {
        let rows = Logs::new(w).since(now - WEEK);
        let (used, week_reset) = Reading::week_now(w, now, &rows)?;
        let start = week_reset - WEEK;
        let falls = Falls::read(w, week_reset);
        let x = |at: i64| {
            let share =
                (at - start).to_f64().unwrap_or_default() / WEEK.to_f64().unwrap_or_default();
            Series::round2(share * 100.0)
        };
        let drawn = |walk: Vec<(i64, f64)>| -> Vec<Value> {
            walk.into_iter()
                .map(|(at, y)| json!([x(at), Series::round2(y)]))
                .collect()
        };
        let (mine, theirs) = Runners::of(w, start).split(&rows);
        let spans = falls.spans(used, start, now);
        let all: Vec<&Row> = rows.iter().collect();
        let full = Series::full_at(w, week_reset, start, now);
        let days: Vec<String> = (0..7)
            .map(|d| {
                Timestamp::from_millisecond(start + d * DAY)
                    .map(|t| t.to_zoned(w.tz.clone()).strftime("%a").to_string())
                    .unwrap_or_default()
            })
            .collect();
        let mut points = Series::week_walk(
            &all,
            &falls.spans(
                if full.is_some() { 100.0 } else { used },
                start,
                full.unwrap_or(now),
            ),
        );
        let (mut extra, mut cap_of) = (vec![], None);
        if let Some(full) = full {
            points.extend(
                (1..)
                    .map(|k| full + k * STEP)
                    .take_while(|t| *t < now)
                    .chain([now])
                    .map(|t| (t, 100.0)),
            );
            extra = Series::past_full(&rows, start, full, now, 100.0 + falls.back());
            if let Some((line, cap)) = Extra::course(&Extra::readings(w), full, now) {
                (extra, cap_of) = (line, Some(cap));
            }
        }
        let mut series = json!({
            "points": drawn(points),
            "builds": drawn(Series::across(&mine, &rows, &spans)),
            "prwatch": drawn(Series::across(&theirs, &rows, &spans)),
            "falls": falls.within(start, now).map(|f| json!({"x": x(f.at), "before": f.before, "after": f.after, "estimate": f.estimate})).collect::<Vec<_>>(),
            "opens": x(week_reset - Pause::FREE_HOURS * HOUR),
            "days": days,
            "start": World::iso(start),
        });
        if extra.iter().any(|p| p.1 > 100.0) {
            series["extra"] = json!(drawn(extra));
            if let Some(cap) = cap_of {
                series["extra_cap"] = json!(cap);
            }
        }
        Some(series)
    }
}
