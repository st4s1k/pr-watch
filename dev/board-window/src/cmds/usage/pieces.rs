use super::lines::{Line, LineFor, Track, Walk, DAY_SECS};
use super::workday::Workday;
use super::{World, HOUR};
use crate::reader::gaterule::{Gate, Mode};
use jiff::tz::TimeZone;
use num_traits::ToPrimitive;
use serde_json::{json, Map, Value};

const SAME_RESET: i64 = HOUR;
const STEP: i64 = HOUR;
const SMOOTH: i64 = 3 * HOUR;

#[derive(Clone, Debug)]
pub struct Piece {
    pub at: i64,
    zone: Option<i32>,
    pub y0: f64,
    pub per_sec: f64,
    pub day: f64,
    raw: Map<String, Value>,
}

impl Piece {
    pub fn new(at: i64, zone: Option<i32>, y0: f64, per_sec: f64, day: f64) -> Piece {
        let raw = json!({"at": null, "y0": y0, "per_sec": per_sec, "day": day});
        Piece {
            at,
            zone,
            y0,
            per_sec,
            day,
            raw: raw.as_object().cloned().unwrap_or_default(),
        }
    }

    fn zoned(text: &str) -> bool {
        let b = text.as_bytes();
        b.len() > 6 && matches!(b[b.len() - 6], b'+' | b'-') && b[b.len() - 3] == b':'
    }

    fn zone_of(text: &str) -> Option<i32> {
        if !Piece::zoned(text) {
            return None;
        }
        let tail = &text[text.len() - 6..];
        let minutes = tail[1..3].parse::<i32>().ok()? * 60 + tail[4..].parse::<i32>().ok()?;
        Some(if tail.starts_with('-') {
            -minutes
        } else {
            minutes
        })
    }

    fn iso_in(ms: i64, zone: Option<i32>, tz: &TimeZone) -> String {
        let minutes = zone.unwrap_or_else(|| {
            jiff::Timestamp::from_millisecond(ms).map_or(0, |t| tz.to_offset(t).seconds() / 60)
        });
        let wall = World::iso(ms + i64::from(minutes) * 60_000);
        let sign = if minutes < 0 { '-' } else { '+' };
        format!(
            "{}{sign}{:02}:{:02}",
            &wall[..wall.len() - 6],
            minutes.abs() / 60,
            minutes.abs() % 60
        )
    }

    pub fn load(w: &World, file: Option<&Value>, reset: i64) -> Vec<Piece> {
        let Some(file) = file else { return vec![] };
        let at = |v: &Value| {
            v.as_str()
                .filter(|t| Piece::zoned(t))
                .and_then(|t| w.moment(t))
        };
        let (Some(week), Some(list)) = (at(&file["week_reset"]), file["pieces"].as_array()) else {
            return vec![];
        };
        if (week - reset).abs() >= SAME_RESET {
            return vec![];
        }
        let mut pieces = vec![];
        for p in list {
            let (Some(raw), Some(when)) =
                (p.as_object(), p["at"].as_str().and_then(|t| w.moment(t)))
            else {
                return vec![];
            };
            let number = |k: &str| raw.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN);
            pieces.push(Piece {
                at: when,
                zone: p["at"].as_str().and_then(Piece::zone_of),
                y0: number("y0"),
                per_sec: number("per_sec"),
                day: number("day"),
                raw: raw.clone(),
            });
        }
        pieces
    }

    fn rest(&self) -> Value {
        let mut raw = self.raw.clone();
        raw.insert("at".into(), Value::Null);
        raw.insert("y0".into(), json!(self.y0));
        raw.insert("per_sec".into(), json!(self.per_sec));
        raw.insert("day".into(), json!(self.day));
        Value::Object(raw)
    }

    pub fn same(a: &[Piece], b: &[Piece]) -> bool {
        a.len() == b.len()
            && a.iter()
                .zip(b)
                .all(|(p, q)| p.at == q.at && p.rest() == q.rest())
    }

    pub fn text(reset: i64, pieces: &[Piece], tz: &TimeZone) -> Value {
        let list: Vec<Value> = pieces
            .iter()
            .map(|p| {
                let mut raw = p.raw.clone();
                raw.insert("at".into(), json!(Piece::iso_in(p.at, p.zone, tz)));
                raw.insert("y0".into(), json!(p.y0));
                raw.insert("per_sec".into(), json!(p.per_sec));
                raw.insert("day".into(), json!(p.day));
                Value::Object(raw)
            })
            .collect();
        json!({"week_reset": World::iso(reset), "pieces": list})
    }

    fn is_overrun(&self) -> bool {
        self.raw.get("overrun") == Some(&Value::Bool(true))
    }

    fn line_at(&self, at: i64) -> f64 {
        Line {
            at0: self.at,
            y0: self.y0,
            per_sec: self.per_sec,
            end: None,
        }
        .at(at)
    }

    fn day(
        g: &Gate,
        at: i64,
        walk: &Walk,
        week_walk: &Walk,
        reset: i64,
        work: Workday,
        tz: &TimeZone,
    ) -> Piece {
        let line = Line::auto(g, Some(work), walk, week_walk, at, reset, tz);
        Piece::new(at, None, line.y0, line.per_sec, work.day)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update(
        g: &Gate,
        saved: &[Piece],
        walk: &Walk,
        week_walk: &Walk,
        now: i64,
        reset: i64,
        work: Workday,
        tz: &TimeZone,
    ) -> Vec<Piece> {
        let mut pieces = saved.to_vec();
        while let Some(last) = pieces.last() {
            let next = Line::next_day(Line::day_start(last.at, reset, tz), reset, tz);
            if next > now {
                break;
            }
            pieces.push(Piece::day(g, next, walk, week_walk, reset, work, tz));
        }
        let room = (100.0
            - Line::own_at(week_walk, now)
            - Workday::kept(g, Mode::AutoDaily, now, reset, Some(work), tz))
        .max(0.0);
        let left = Track::secs(reset - now);
        let target = if left > 0.0 { room / left } else { 0.0 };
        let own = Line::own_at(walk, now);
        let Some(last) = pieces.last().cloned() else {
            pieces.push(Piece::overrun(now, own, target, work));
            return pieces;
        };
        if own > last.line_at(now) + 1e-9 {
            if last.is_overrun() && last.at >= Line::day_start(now, reset, tz) {
                pieces.pop();
            }
            pieces.push(Piece::overrun(now, own, target, work));
        } else if now - last.at >= STEP {
            let eased =
                (now - last.at).to_f64().unwrap_or_default() / SMOOTH.to_f64().unwrap_or_default();
            let per_sec = last.per_sec + (target - last.per_sec) * eased.min(1.0);
            pieces.push(Piece::new(now, None, last.line_at(now), per_sec, work.day));
        }
        pieces
    }

    fn overrun(now: i64, own: f64, per_sec: f64, work: Workday) -> Piece {
        let mut p = Piece::new(now, None, own, per_sec, work.day);
        p.raw.insert("overrun".into(), Value::Bool(true));
        p
    }

    pub fn from_now(saved: &[Piece], rate: f64, own: f64, now: i64) -> Vec<Piece> {
        let per_sec = rate / DAY_SECS;
        let mut pieces = saved.to_vec();
        if pieces
            .last()
            .is_none_or(|p| (p.per_sec - per_sec).abs() > 1e-12)
        {
            pieces.push(Piece::new(now, None, own, per_sec, 0.0));
        }
        pieces
    }

    pub fn rate_line<'a>(pieces: &'a [Piece]) -> LineFor<'a> {
        let line = pieces.last().map(|p| Line {
            at0: p.at,
            y0: p.y0,
            per_sec: p.per_sec,
            end: None,
        });
        Box::new(move |_| {
            Track::Line(line.unwrap_or(Line {
                at0: 0,
                y0: 0.0,
                per_sec: 0.0,
                end: None,
            }))
        })
    }

    pub fn line_for<'a>(pieces: &'a [Piece], reset: i64, tz: &'a TimeZone) -> LineFor<'a> {
        Box::new(move |moment| {
            let Some(i) = pieces.iter().rposition(|p| p.at <= moment) else {
                return Track::Line(Line {
                    at0: moment,
                    y0: pieces[0].y0,
                    per_sec: 0.0,
                    end: Some(pieces[0].at),
                });
            };
            let p = &pieces[i];
            Track::Line(Line {
                at0: p.at,
                y0: p.y0,
                per_sec: p.per_sec,
                end: Some(pieces.get(i + 1).map_or_else(
                    || Line::next_day(Line::day_start(p.at, reset, tz), reset, tz),
                    |q| q.at,
                )),
            })
        })
    }
}

#[cfg(test)]
#[path = "tests/pieces.rs"]
mod tests;
