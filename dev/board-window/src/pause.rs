// When builds pause and go on, by the pause curve: it was devboard/hooks/gatepause.ts, only the part the room uses
// (the maintainer, 2026-10-20: "for the pause line the same ... starting slow and then gradually becoming parallel").
// x in % of the week's time, y in % of the week used.
use crate::curve::{first_x, pause_cal, pause_y, shape_of, WEEK_MS};
use crate::gate::{pace_ms, points_of, resume_of, Pace, FREE_MS};
use crate::reader::usage::Usage;
use jiff::tz::TimeZone;

/// The pause curve of the week, as one type
pub struct PauseLine;

impl PauseLine {
    /// How far the line a build must fit under is dropped from the pause line, in points: 0 until a wait holds
    fn drop_of(u: &Usage) -> f64 {
        let line = if u.held.is_some() {
            resume_of(u)
        } else {
            points_of(u)
        };
        points_of(u) - line
    }

    /// Where builds pause `minutes` after the read, in % of the week: the pause curve then (the resume line's while a wait
    /// holds); none from the week's last 12 h on (no pause then). With no pace line read, the calendar now, as it stays
    pub fn at(u: &Usage, minutes: f64, tz: &TimeZone) -> Option<f64> {
        let sh = shape_of(&u.gate);
        let Some(l) = pace_ms(u, tz) else {
            return Some(pause_cal(&sh, u.line()?.calendar?, Self::drop_of(u)));
        };
        let at = l.now as f64 + minutes * 60000.0;
        (at < l.to as f64 - FREE_MS)
            .then(|| pause_y(&sh, l.x(l.from as f64), l.x(at), Self::drop_of(u)))
    }

    /// The pause line where the calendar is at `cal` %, the line a build must fit under (the resume line's while a wait holds)
    pub fn point(u: &Usage, cal: f64) -> f64 {
        pause_cal(&shape_of(&u.gate), cal, Self::drop_of(u))
    }

    /// The pause line where the calendar is at `cal` %, the mark the card says ("pause 55 %"), to a tenth
    pub fn mark(u: &Usage, cal: f64) -> f64 {
        (pause_cal(&shape_of(&u.gate), cal, 0.0) * 10.0).round() / 10.0
    }

    /// When the resume line (the pause curve less the gap: a wait ends there) climbs to `used`, in ms, not rounded; none when
    /// it does not before the reset
    fn climbs(u: &Usage, l: &Pace, used: f64) -> Option<f64> {
        let (sh, from, drop) = (
            shape_of(&u.gate),
            l.x(l.from as f64),
            points_of(u) - resume_of(u),
        );
        let x = first_x(|t| pause_y(&sh, from, t, drop) >= used, from, 100.0)?;
        Some(l.to as f64 - WEEK_MS + x / 100.0 * WEEK_MS)
    }

    /// When the resume line climbs to `used` % of the week, in ms, not rounded, as the gate says a build's room comes; none
    /// from the week's last 12 h on (no pause then) or with no pace line read
    pub fn room_at(u: &Usage, used: f64, tz: &TimeZone) -> Option<f64> {
        let l = pace_ms(u, tz)?;
        let at = Self::climbs(u, &l, used)?;
        (at < l.to as f64 - FREE_MS).then_some(at)
    }
}
