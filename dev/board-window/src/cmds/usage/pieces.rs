// Auto (daily)'s line in pieces (twin of usage/pieces.ts; the maintainer, 2026-10-20: "the slope should change from the
// present not the past as well"; 2026-11-13: an overrun starts the line again at the builds' use, the pace is set from now
// each hour). A look adds the day's start piece for each day missed since the last piece. Then, where the builds' use is over
// the line (or there is no piece yet), a piece at now from the builds' use, its slope what the week has left less the share
// kept, over the time to the reset (an "overrun" piece; one still of today is replaced, not followed). Else, once an hour,
// a pace piece from the line's value now, its slope eased over 3 h to that target. The line before a piece never moves. The
// pieces of the week are kept in state/gate-pieces.json for the gate's next look and the devboard's charts:
//   {"week_reset": ISO, "pieces": [{"at": ISO, "y0": % of the week, "per_sec": % a second, "day": the work day, %}]}
use super::lines::{auto_line, day_start, kept, line_from, next_day, own_at, secs, Line, LineFor, Track, Walk};
use super::workday::Workday;
use super::week::iso;
use super::{World, HOUR};
use crate::reader::gaterule::{Gate, Mode};
use jiff::tz::TimeZone;
use serde_json::{json, Map, Value};

const SAME_RESET: i64 = HOUR; // the same weekly reset, give or take its seconds
const STEP: i64 = HOUR; // a pace piece at most once an hour
const SMOOTH: i64 = 3 * HOUR; // a new pace reaches its target over 3 h

/// A piece: its start, the line's use there (`y0`), its slope, the work day it was made with, and the piece as the file has
/// it (its other keys kept)
#[derive(Clone, Debug)]
pub struct Piece {
    pub at: i64,
    /// The zone its start is written in, minutes east of UTC (none: this Mac's)
    zone: Option<i32>,
    pub y0: f64,
    pub per_sec: f64,
    pub day: f64,
    raw: Map<String, Value>,
}

fn piece(at: i64, zone: Option<i32>, y0: f64, per_sec: f64, day: f64) -> Piece {
    let raw = json!({"at": null, "y0": y0, "per_sec": per_sec, "day": day});
    Piece { at, zone, y0, per_sec, day, raw: raw.as_object().cloned().unwrap_or_default() }
}

/// Whether the words end in a zone (+02:00): a time with none, or a Z, is turned down
fn zoned(text: &str) -> bool {
    let b = text.as_bytes();
    b.len() > 6 && matches!(b[b.len() - 6], b'+' | b'-') && b[b.len() - 3] == b':'
}

/// The zone the words end in, minutes east of UTC (none: they name none)
fn zone_of(text: &str) -> Option<i32> {
    if !zoned(text) {
        return None;
    }
    let tail = &text[text.len() - 6..];
    let minutes = tail[1..3].parse::<i32>().ok()? * 60 + tail[4..].parse::<i32>().ok()?;
    Some(if tail.starts_with('-') { -minutes } else { minutes })
}

/// A moment as ISO words in `zone` (none: this Mac's, as `tz` has it then), its fraction only when there is one
fn iso_in(ms: i64, zone: Option<i32>, tz: &TimeZone) -> String {
    let minutes = zone.unwrap_or_else(|| jiff::Timestamp::from_millisecond(ms).map_or(0, |t| tz.to_offset(t).seconds() / 60));
    let wall = iso(ms + i64::from(minutes) * 60_000);
    let sign = if minutes < 0 { '-' } else { '+' };
    format!("{}{sign}{:02}:{:02}", &wall[..wall.len() - 6], minutes.abs() / 60, minutes.abs() % 60)
}

/// This week's pieces from the file's content (none: no file), none when it has none, is not readable or is of another week
pub fn load(w: &World, file: Option<&Value>, reset: i64) -> Vec<Piece> {
    let Some(file) = file else { return vec![] };
    let at = |v: &Value| v.as_str().filter(|t| zoned(t)).and_then(|t| w.moment(t));
    let (Some(week), Some(list)) = (at(&file["week_reset"]), file["pieces"].as_array()) else { return vec![] };
    if (week - reset).abs() >= SAME_RESET {
        return vec![];
    }
    let mut pieces = vec![];
    for p in list {
        let (Some(raw), Some(when)) = (p.as_object(), p["at"].as_str().and_then(|t| w.moment(t))) else { return vec![] };
        let number = |k: &str| raw.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN);
        pieces.push(Piece { at: when, zone: p["at"].as_str().and_then(zone_of), y0: number("y0"), per_sec: number("per_sec"), day: number("day"), raw: raw.clone() });
    }
    pieces
}

/// A piece without its start: its keys with its numbers as they are now
fn rest(p: &Piece) -> Value {
    let mut raw = p.raw.clone();
    raw.insert("at".into(), Value::Null);
    raw.insert("y0".into(), json!(p.y0));
    raw.insert("per_sec".into(), json!(p.per_sec));
    raw.insert("day".into(), json!(p.day));
    Value::Object(raw)
}

/// Whether two lists of pieces are the same
pub fn same(a: &[Piece], b: &[Piece]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(p, q)| p.at == q.at && rest(p) == rest(q))
}

/// The file's content for the pieces
pub fn text(reset: i64, pieces: &[Piece], tz: &TimeZone) -> Value {
    let list: Vec<Value> = pieces
        .iter()
        .map(|p| {
            let mut raw = p.raw.clone();
            raw.insert("at".into(), json!(iso_in(p.at, p.zone, tz)));
            raw.insert("y0".into(), json!(p.y0));
            raw.insert("per_sec".into(), json!(p.per_sec));
            raw.insert("day".into(), json!(p.day));
            Value::Object(raw)
        })
        .collect();
    json!({"week_reset": iso(reset), "pieces": list})
}

impl Piece {
    /// Whether it was made at a look that found the builds over the line
    fn is_overrun(&self) -> bool {
        self.raw.get("overrun") == Some(&Value::Bool(true))
    }

    /// The line's use at `at`
    fn line_at(&self, at: i64) -> f64 {
        line_from(&Line { at0: self.at, y0: self.y0, per_sec: self.per_sec, end: None }, at)
    }
}

/// The piece for the day that starts at `at`: from the builds' own use, the slope the day's line gives
fn day_piece(g: &Gate, at: i64, walk: &Walk, week_walk: &Walk, reset: i64, work: Workday, tz: &TimeZone) -> Piece {
    let line = auto_line(g, Some(work), walk, week_walk, at, reset, tz);
    piece(at, None, line.y0, line.per_sec, work.day)
}

/// `saved` with what is new at `now` (see the top). `walk`: the builds' own course, `week_walk`: the week's
#[allow(clippy::too_many_arguments)]
pub fn update(g: &Gate, saved: &[Piece], walk: &Walk, week_walk: &Walk, now: i64, reset: i64, work: Workday, tz: &TimeZone) -> Vec<Piece> {
    let mut pieces = saved.to_vec();
    while let Some(last) = pieces.last() {
        let next = next_day(day_start(last.at, reset, tz), reset, tz);
        if next > now {
            break;
        }
        pieces.push(day_piece(g, next, walk, week_walk, reset, work, tz));
    }
    let room = (100.0 - own_at(week_walk, now) - kept(g, Mode::AutoDaily, now, reset, Some(work), tz)).max(0.0);
    let left = secs(reset - now);
    let target = if left > 0.0 { room / left } else { 0.0 };
    let own = own_at(walk, now);
    let Some(last) = pieces.last().cloned() else {
        pieces.push(overrun(now, own, target, work));
        return pieces;
    };
    if own > last.line_at(now) + 1e-9 {
        if last.is_overrun() && last.at >= day_start(now, reset, tz) {
            pieces.pop(); // replaced, not followed
        }
        pieces.push(overrun(now, own, target, work));
    } else if now - last.at >= STEP {
        let eased = (now - last.at) as f64 / SMOOTH as f64;
        let per_sec = last.per_sec + (target - last.per_sec) * eased.min(1.0);
        pieces.push(piece(now, None, last.line_at(now), per_sec, work.day));
    }
    pieces
}

/// A piece at `now` from the builds' use there, marked as made by an overrun
fn overrun(now: i64, own: f64, per_sec: f64, work: Workday) -> Piece {
    let mut p = piece(now, None, own, per_sec, work.day);
    p.raw.insert("overrun".into(), Value::Bool(true));
    p
}

/// A function from a moment to the line there: the last piece that began by then, a line to the next piece or the next day's
/// start; before the first piece, flat at its start
pub fn line_for<'a>(pieces: &'a [Piece], reset: i64, tz: &'a TimeZone) -> LineFor<'a> {
    Box::new(move |moment| {
        let Some(i) = pieces.iter().rposition(|p| p.at <= moment) else {
            return Track::Line(Line { at0: moment, y0: pieces[0].y0, per_sec: 0.0, end: Some(pieces[0].at) });
        };
        let p = &pieces[i];
        Track::Line(Line { at0: p.at, y0: p.y0, per_sec: p.per_sec, end: Some(pieces.get(i + 1).map_or_else(|| next_day(day_start(p.at, reset, tz), reset, tz), |q| q.at)) })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cmds::usage::lines::gate;

    fn berlin() -> TimeZone {
        TimeZone::get("Europe/Berlin").unwrap()
    }

    const WORK: Workday = Workday { day: 10.0, weekend: 5.0, end: 18.0 };

    /// The day piece of Tue 2026-11-10 07:00, from `y0` at 5 % a day
    fn tuesday_piece(tz: &TimeZone, y0: f64) -> Piece {
        piece(crate::clock::Clock::iso("2026-11-10T07:00:00", tz).unwrap(), None, y0, 5.0 / 86400.0, 10.0)
    }

    #[test]
    fn a_piece_made_at_midnight_does_not_hide_the_next_morning() {
        let tz = berlin();
        let at = |t: &str| crate::clock::Clock::iso(t, &tz).unwrap();
        let (reset, g) = (at("2026-07-20T07:00:00"), Gate::default());
        let morning = piece(at("2026-07-14T07:00:00"), None, 5.0, 0.0001, 1.0);
        let night = piece(at("2026-07-15T00:05:00"), Some(0), 6.0, 0.0001, 2.0);
        let work = Workday { day: 2.0, weekend: 2.0, end: 18.0 };
        let made = update(&g, &[morning, night], &vec![], &vec![], at("2026-07-15T07:30:00"), reset, work, &tz);
        assert_eq!(made.len(), 3, "Tuesday's 07:00 piece is added");
        assert_eq!(made[2].at, at("2026-07-15T07:00:00"));
        let line = line_for(&made[..2], reset, &tz);
        let Track::Line(l) = line(at("2026-07-15T03:00:00")) else { panic!("a line") };
        assert_eq!(l.end, Some(at("2026-07-15T07:00:00")), "the night piece ends at the day's start");
    }

    #[test]
    fn a_first_piece_mid_day_starts_at_the_look_from_the_builds_use_then() {
        let tz = berlin();
        let at = |t: &str| crate::clock::Clock::iso(t, &tz).unwrap();
        let (reset, now, g) = (at("2026-11-16T07:00:00"), at("2026-11-09T10:14:00"), Gate::default());
        let walk: Walk = vec![(at("2026-11-09T07:30:00"), 0.6), (at("2026-11-09T09:00:00"), 1.3)];
        let work = Workday { day: 12.0, weekend: 6.0, end: 18.0 };
        let made = update(&g, &[], &walk, &walk, now, reset, work, &tz);
        assert_eq!(made[0].at, now, "the line starts at the look, not the day's start");
        assert!((made[0].y0 - 1.3).abs() < 1e-9, "from what the builds used by then, got {}", made[0].y0);
        // Mon 10:14: Mon to Fri = 5 × 12, Sat and Sun = 2 × 6 kept; the rest of the week over the time to the reset
        let target = (100.0 - 1.3 - 72.0) / secs(reset - now);
        assert!((made[0].per_sec - target).abs() < 1e-12, "the slope is the target, got {}", made[0].per_sec);
    }

    #[test]
    fn an_overrun_starts_the_line_at_the_builds_use() {
        let tz = berlin();
        let at = |t: &str| crate::clock::Clock::iso(t, &tz).unwrap();
        let (reset, now, g) = (at("2026-11-16T07:00:00"), at("2026-11-10T13:01:00"), Gate::default());
        let saved = vec![tuesday_piece(&tz, 1.3 - 5.0 * 361.0 / 1440.0)]; // the line is 1.3 % at 13:01
        let (walk, week): (Walk, Walk) = (vec![(now, 3.2)], vec![(now, 27.6)]);
        let made = update(&g, &saved, &walk, &week, now, reset, WORK, &tz);
        let last = made.last().unwrap();
        assert_eq!((last.at, last.y0, last.is_overrun()), (now, 3.2, true));
        // kept 4 × 10 + 2 × 5 = 50, room 100 - 27.6 - 50 = 22.4 over 5.75 days
        assert!((last.per_sec - 22.4 / secs(reset - now)).abs() < 1e-12);
        let track = line_for(&made, reset, &tz)(now);
        let back = gate(3.2, 27.6, &track, now, reset, 0.4, 50.0).back.unwrap();
        assert!(back < now + 3 * HOUR, "the next build waits under 3 h, back at +{} min", (back - now) / 60_000);
    }

    #[test]
    fn ten_looks_while_a_build_spends_leave_one_overrun_piece() {
        let tz = berlin();
        let at = |t: &str| crate::clock::Clock::iso(t, &tz).unwrap();
        let (reset, start, g) = (at("2026-11-16T07:00:00"), at("2026-11-10T13:01:00"), Gate::default());
        let mut made = vec![tuesday_piece(&tz, 1.3 - 5.0 * 361.0 / 1440.0)];
        for i in 0..10 {
            let now = start + i * 6 * 60_000;
            let (walk, week): (Walk, Walk) = (vec![(now, 3.2 + 0.05 * i as f64)], vec![(now, 27.6 + 0.05 * i as f64)]);
            made = update(&g, &made, &walk, &week, now, reset, WORK, &tz);
        }
        let overruns: Vec<&Piece> = made.iter().filter(|p| p.is_overrun()).collect();
        assert_eq!(overruns.len(), 1, "each look replaces the last overrun piece");
        assert_eq!(overruns[0].at, start + 9 * 6 * 60_000, "at the tenth look");
        assert_eq!(made.len(), 2, "the day's piece and the overrun piece");
    }

    #[test]
    fn a_pace_piece_comes_once_an_hour_and_eases_to_the_target() {
        let tz = berlin();
        let at = |t: &str| crate::clock::Clock::iso(t, &tz).unwrap();
        let (reset, g) = (at("2026-11-16T07:00:00"), Gate::default());
        let saved = vec![tuesday_piece(&tz, 0.0)];
        let (half, hour) = (at("2026-11-10T07:30:00"), at("2026-11-10T08:00:00"));
        let (walk, week): (Walk, Walk) = (vec![], vec![]);
        assert_eq!(update(&g, &saved, &walk, &week, half, reset, WORK, &tz).len(), 1, "30 min after the last piece: nothing");
        let made = update(&g, &saved, &walk, &week, hour, reset, WORK, &tz);
        assert_eq!(made.len(), 2);
        // kept 4 × 10 + 2 × 5 = 50, so the room is 50 over the time to the reset
        let (before, target) = (saved[0].per_sec, 50.0 / secs(reset - hour));
        assert!((made[1].per_sec - (before + (target - before) / 3.0)).abs() < 1e-12, "a third of the way, got {}", made[1].per_sec);
        assert!(!made[1].is_overrun());
    }
}
