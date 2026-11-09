// Auto (daily)'s line in pieces (twin of usage/pieces.ts; the maintainer, 2026-10-20: "the slope should change from the
// present not the past as well"). Each recalculation, the day's start (the reset's hour) or the learned work day changing
// mid-day, starts a new piece from where the line stands then; the line before it never moves. The pieces of the week are
// kept in state/gate-pieces.json for the gate's next look and the devboard's charts:
//   {"week_reset": ISO, "start": ISO, "pieces": [{"at": ISO, "y0": % of the week, "per_sec": % a second, "day": the work day, %}]}
use super::lines::{auto_line, day_start, line_from, next_day, own_at, secs, Line, LineFor, Track, Walk};
use super::week::iso;
use super::{World, HOUR};
use crate::reader::gaterule::{Gate, Mode};
use jiff::tz::TimeZone;
use serde_json::{json, Map, Value};

const SAME_RESET: i64 = HOUR; // the same weekly reset, give or take its seconds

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
/// or another start of its line (a refill: the builds' use starts again from it, so the pieces before it are not this line's)
pub fn load(w: &World, file: Option<&Value>, reset: i64, start: i64) -> Vec<Piece> {
    let Some(file) = file else { return vec![] };
    let at = |v: &Value| v.as_str().filter(|t| zoned(t)).and_then(|t| w.moment(t));
    let (Some(week), Some(from), Some(list)) = (at(&file["week_reset"]), at(&file["start"]), file["pieces"].as_array()) else { return vec![] };
    if (week - reset).abs() >= SAME_RESET || (from - start).abs() >= SAME_RESET {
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
pub fn text(reset: i64, start: i64, pieces: &[Piece], tz: &TimeZone) -> Value {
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
    json!({"week_reset": iso(reset), "start": iso(start), "pieces": list})
}

/// The piece for the day that starts at `at`: from the builds' own use, the slope the day's line gives
#[allow(clippy::too_many_arguments)]
fn day_piece(g: &Gate, at: i64, walk: &Walk, week_walk: &Walk, reset: i64, day: f64, end: f64, tz: &TimeZone) -> Piece {
    let line = auto_line(g, Some(day), walk, week_walk, at, reset, end, tz);
    piece(at, None, line.y0, line.per_sec, day)
}

/// `saved` with what is new at `now`: a piece at each day's start missed since its last piece, then, when the learned work
/// day `day` is not the last piece's, a piece at `now` from the line's value there, its slope what the week has left less
/// the share kept over the time to the reset. `walk`: the builds' own course, `week_walk`: the week's
#[allow(clippy::too_many_arguments)]
pub fn update(g: &Gate, saved: &[Piece], walk: &Walk, week_walk: &Walk, now: i64, reset: i64, day: f64, end: f64, tz: &TimeZone) -> Vec<Piece> {
    let mut pieces = saved.to_vec();
    if pieces.is_empty() {
        // A first piece mid-day starts at the look, from the builds' use then: what ran before it ran free
        let first = day_piece(g, day_start(now, reset, tz), walk, week_walk, reset, day, end, tz);
        pieces.push(Piece { at: now.max(first.at), y0: own_at(walk, now.max(first.at)), ..first });
    }
    loop {
        let next = next_day(day_start(pieces[pieces.len() - 1].at, reset, tz), reset, tz);
        if next > now {
            break;
        }
        pieces.push(day_piece(g, next, walk, week_walk, reset, day, end, tz));
    }
    let last = pieces[pieces.len() - 1].clone();
    if (last.day - day).abs() > 1e-9 && last.at < now {
        let kept = super::lines::kept(g, Mode::AutoDaily, now, reset, Some(day), end, tz);
        let room = (100.0 - own_at(week_walk, now) - kept).max(0.0);
        let left = secs(reset - now);
        let line = Line { at0: last.at, y0: last.y0, per_sec: last.per_sec, end: None };
        pieces.push(piece(now, Some(0), line_from(&line, now), if left > 0.0 { room / left } else { 0.0 }, day));
    }
    pieces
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

    #[test]
    fn a_piece_made_at_midnight_does_not_hide_the_next_morning() {
        let tz = TimeZone::get("Europe/Berlin").unwrap();
        let at = |t: &str| crate::clock::iso(t, &tz).unwrap();
        let (reset, g) = (at("2026-07-20T07:00:00"), Gate::default());
        let morning = piece(at("2026-07-14T07:00:00"), None, 5.0, 0.0001, 1.0);
        let night = piece(at("2026-07-15T00:05:00"), Some(0), 6.0, 0.0001, 2.0);
        let made = update(&g, &[morning, night], &vec![], &vec![], at("2026-07-15T10:00:00"), reset, 2.0, 18.0, &tz);
        assert_eq!(made.len(), 3, "Tuesday's 07:00 piece is added");
        assert_eq!(made[2].at, at("2026-07-15T07:00:00"));
        let line = line_for(&made[..2], reset, &tz);
        let Track::Line(l) = line(at("2026-07-15T03:00:00")) else { panic!("a line") };
        assert_eq!(l.end, Some(at("2026-07-15T07:00:00")), "the night piece ends at the day's start");
    }

    #[test]
    fn a_first_piece_mid_day_starts_at_the_look_from_the_builds_use_then() {
        let tz = TimeZone::get("Europe/Berlin").unwrap();
        let at = |t: &str| crate::clock::iso(t, &tz).unwrap();
        let (reset, now, g) = (at("2026-11-09T07:00:00"), at("2026-11-09T10:14:00"), Gate::default());
        let walk: Walk = vec![(at("2026-11-09T07:30:00"), 0.6), (at("2026-11-09T09:00:00"), 1.3)];
        let made = update(&g, &[], &walk, &walk, now, reset, 12.0, 18.0, &tz);
        assert_eq!(made[0].at, now, "the line starts at the look, not the day's start");
        assert!((made[0].y0 - 1.3).abs() < 1e-9, "from what the builds used by then, got {}", made[0].y0);
    }
}
