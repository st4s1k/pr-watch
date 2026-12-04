use crate::clock::Clock;
use crate::cmds::usage::chatroom::ChatRoom;
use crate::cmds::usage::lines::Line;
use crate::curve::WEEK_MS;
use crate::reader::usage::Usage;
use jiff::tz::TimeZone;
use jiff::Timestamp;
use num_traits::ToPrimitive;

pub const FREE_MS: f64 = 12.0 * 3600.0 * 1000.0;
pub type At = [f64; 2];

pub fn keep_line(u: &Usage) -> Option<f64> {
    Some(100.0 - u.keep?)
}

pub struct Pace {
    pub from: i64,
    pub to: i64,
    pub now: i64,
}

pub fn pace_ms(u: &Usage, tz: &TimeZone) -> Option<Pace> {
    let line = u.pace_line.as_ref()?;
    let (from, to, now) = (
        Clock::iso(&line.from, tz)?,
        Clock::iso(&line.to, tz)?,
        Clock::iso(&line.now, tz)?,
    );
    (to > from).then_some(Pace { from, to, now })
}

impl Pace {
    pub fn x(&self, ms: f64) -> f64 {
        (ms - (self.to.to_f64().unwrap_or_default() - WEEK_MS)) / WEEK_MS * 100.0
    }
}

pub fn used_of(u: &Usage) -> Option<f64> {
    u.used()
}

fn week_room_of(u: &Usage, tz: &TimeZone) -> Option<(Pace, Line, i64, f64)> {
    let pace = pace_ms(u, tz)?;
    let (line, until, room) = ChatRoom::room(used_of(u)?, pace.now, pace.to, tz);
    Some((pace, line, until, room))
}

pub fn follow_line(used: f64, day: i64, reset: i64) -> Line {
    Line::week(used, day, reset)
}

fn followed(u: &Usage, tz: &TimeZone) -> Option<(Pace, Line, i64, f64)> {
    let [x0, y0] = u.follow?;
    let pace = pace_ms(u, tz)?;
    let day = (pace.to.to_f64()? - WEEK_MS + x0 / 100.0 * WEEK_MS).to_i64()?;
    let l = follow_line(y0, day, pace.to);
    let until = Line::next_day(day, pace.to, tz).min(pace.to);
    Some((pace, l, until, l.climb(until)))
}

pub fn week_line_path(u: &Usage, tz: &TimeZone) -> Option<Vec<At>> {
    let (pace, l, until, _) = followed(u, tz).or_else(|| week_room_of(u, tz))?;
    let end = l.end?;
    [l.at0, until, end]
        .iter()
        .map(|at| Some([pace.x(at.to_f64()?), l.at(*at)]))
        .collect()
}

pub fn week_room(u: &Usage, tz: &TimeZone) -> Option<(f64, String)> {
    let (_, l, until, room) = week_room_of(u, tz)?;
    let at = Timestamp::from_millisecond(until)
        .ok()?
        .to_zoned(tz.clone());
    Some((
        l.at(until),
        format!("{room:.1} % until {}", at.strftime("%H:%M")),
    ))
}

pub fn now_ms(u: &Usage, tz: &TimeZone) -> i64 {
    pace_ms(u, tz).map_or_else(|| Timestamp::now().as_millisecond(), |p| p.now)
}

pub fn points_of(u: &Usage) -> f64 {
    crate::spend::effective_points(&u.gate, now_ms(u, &TimeZone::system()))
}

pub fn resume_on(u: &Usage) -> bool {
    u.gate.resume
}

pub fn resume_of(u: &Usage) -> f64 {
    if !resume_on(u) {
        return points_of(u);
    }
    (points_of(u) - u.gate.gap.max(0.0)).max(0.0)
}

pub fn calendar_of(u: &Usage, tz: &TimeZone) -> Option<f64> {
    match pace_ms(u, tz) {
        Some(l) => Some((l.now - l.from).to_f64()? / (l.to - l.from).to_f64()? * 100.0),
        None => u.line()?.calendar,
    }
}
