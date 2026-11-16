// What the usage gate does this week, in /progress's words (the TypeScript reader's words.ts gateWords and usage, gate.ts
// gateParts, gateOf, todayOf, stopWords and gatepause.ts overPause), on the typed Usage: "37.4 % of the week · calendar 33.0 % ·
// 4 points ahead" and the gate's words after it: "builds pause past 5 points ahead, builds go on about Thu 14:20, no pause from
// Sun 20:00", "builds never wait", "builds stop at 80 %", or the builds' own line ("builds 36 % of their 40 %").
use super::lines::{cut, round, tenth, width, LINE};
use crate::budget::allowed_of;
use crate::pause::PauseLine;
use crate::reader::gaterule::Mode;
use crate::reader::usage::Usage;
use crate::cmds::usage::figures::Figures as Line;
use jiff::tz::TimeZone;

/// The first number of a text, 0 when it starts with none: JavaScript's parseFloat
fn leading(s: &str) -> f64 {
    let end = s.trim_start().find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(s.trim_start().len());
    s.trim_start()[..end].parse().unwrap_or(0.0)
}

/// How far ahead of the calendar the week runs, in points (0 on pace or behind)
fn ahead_of(l: &Line) -> f64 {
    if l.pace.contains("ahead") { leading(&l.pace) } else { 0.0 }
}

/// How far under it, in points (0 on pace or ahead); the pace says "to spare", old state files "behind"
fn behind_of(l: &Line) -> f64 {
    if l.pace.contains("behind") || l.pace.contains("to spare") { leading(&l.pace) } else { 0.0 }
}

/// Whether the week is over the pause line now, by the points it is ahead (behind: under 0), to the hundredth
fn over_pause(u: &Usage, l: &Line) -> bool {
    let cal = l.calendar.unwrap_or(0.0);
    ahead_of(l) - behind_of(l) - (PauseLine::point(u, cal) - cal) > 0.005
}

/// What the gate does now: whether it is on (the pause line or the builds' own line holds) and whether builds wait now
struct Gate {
    on: bool,
    waits: bool,
}

/// The builds' own use so far, % of the week, from the line's words; 0 when it did not say it
fn builds_of(u: &Usage) -> f64 {
    u.builds().unwrap_or(0.0)
}

fn gate_of(u: &Usage, l: &Line, tz: &TimeZone) -> Gate {
    let used = u.used().unwrap_or(0.0);
    let mode = u.gate.mode;
    match mode {
        Mode::Budget | Mode::Rate | Mode::Auto | Mode::AutoDaily => {
            let allowed = allowed_of(u, tz);
            let stop = if mode == Mode::AutoDaily { crate::gate::keep_line(u) } else { None };
            let over = u.held.is_some() || allowed.is_some_and(|a| builds_of(u) > a) || stop.is_some_and(|s| used > s);
            Gate { on: true, waits: (matches!(mode, Mode::Auto | Mode::AutoDaily) || !l.free) && over }
        }
        Mode::Workdays | Mode::Share => Gate { on: false, waits: crate::gate::keep_line(u).is_some_and(|line| used > line) },
        Mode::Calendar => {
            let pause = l.calendar.map(|cal| PauseLine::mark(u, cal));
            let pauses = !l.free && pause.is_some_and(|p| p <= 100.0);
            Gate { on: true, waits: pauses && over_pause(u, l) }
        }
        Mode::Whole => Gate { on: false, waits: false },
    }
}

/// What the gate says builds do under a choice that keeps a share, or none: "builds never wait" (the whole week), "builds stop
/// at 84 %" (work days, a share); none in the others
fn stop_words(u: &Usage) -> Option<String> {
    match u.gate.mode {
        Mode::Whole => Some("builds never wait".into()),
        Mode::Workdays | Mode::Share => Some(format!("builds stop at {} %", crate::gate::keep_line(u).map_or("unknown".to_string(), |k| k.to_string()))),
        _ => None,
    }
}

/// The gate's words in parts, from the most to the least needed; none when it is off
fn gate_parts(u: &Usage, l: &Line, tz: &TimeZone) -> Vec<String> {
    let g = gate_of(u, l, tz);
    if !g.on {
        return vec![];
    }
    if l.free {
        return vec!["no pause in the week's last 12 h".into()];
    }
    let opens = (!l.opens.is_empty()).then(|| format!("no pause from {}", l.opens));
    let back = if l.back.is_empty() { None } else { Some(format!("builds go on about {}", l.back)) };
    let ahead = ahead_of(l);
    // a day's line (rate, auto daily): what the builds used today and their line today
    if let (true, Some(allowed), Some(from)) = (u.gate.mode.day_line(), allowed_of(u, tz), u.rate_from()) {
        let own = (builds_of(u) - from).max(0.0);
        let head = format!("builds {} % of their {} % today", round(own), round(allowed - from));
        return [Some(head), back.filter(|_| g.waits), opens].into_iter().flatten().collect();
    }
    if let Some(budget) = u.budget() {
        let head = format!("builds {} % of their {} %", round(builds_of(u)), budget);
        return [Some(head), back.filter(|_| g.waits), opens].into_iter().flatten().collect();
    }
    if g.waits {
        return [Some(format!("{} % ahead", tenth(ahead))), back, opens].into_iter().flatten().collect();
    }
    let head = if ahead > 0.0 { format!("{} % ahead ({} % allowed)", tenth(ahead), u.gate.points) } else { "on pace".to_string() };
    [Some(head), opens].into_iter().flatten().collect()
}

/// What the usage gate does, by what builds may use
fn gate_words(u: &Usage, l: &Line, tz: &TimeZone) -> String {
    if let Some(stop) = stop_words(u) {
        return stop;
    }
    if l.free {
        return "no pause in the week's last 12 h".into();
    }
    let parts = gate_parts(u, l, tz);
    if u.gate.mode.own_line() {
        return parts.join(", ");
    }
    let ahead = if u.gate.points != 0.0 { format!("{} points ahead", u.gate.points) } else { "the calendar".to_string() };
    format!("builds pause past {ahead}{}", parts.iter().skip(1).map(|p| format!(", {p}")).collect::<String>())
}

/// "4 points ahead", "3 points to spare" as the line says the pace; an old line's "12 % ahead" is points too
fn pace_words(pace: &str) -> String {
    for (side, word) in [(" % ahead", "ahead"), (" % behind", "to spare"), (" % to spare", "to spare")] {
        if let Some(num) = pace.strip_suffix(side) {
            return format!("{num} points {word}");
        }
    }
    pace.to_string()
}

/// Usage in one line: the week against the calendar and the gate, the gate on a line of its own when both do not fit (the week
/// only: the 5-hour windows never run out, 2026-10-04). A line that cannot be read: unknown, with why
pub fn usage(u: &Usage, tz: &TimeZone) -> Vec<String> {
    let l = match &u.line {
        Ok(l) => l,
        Err(why) => return vec![format!("  unknown usage: {why}")],
    };
    let mut parts = vec![format!("{} % of the week", tenth(u.used().unwrap_or(l.week)))];
    if let Some(cal) = l.calendar {
        parts.push(format!("calendar {} %", tenth(cal)));
        parts.push(pace_words(&l.pace));
    }
    let week = format!("  {}", parts.into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" · "));
    let gate = if l.calendar.is_some() { gate_words(u, l, tz) } else { String::new() };
    if gate.is_empty() {
        return vec![week];
    }
    let one = format!("{week} · {gate}");
    if width(&one) <= LINE { vec![one] } else { vec![week, cut(&format!("  {gate}"), LINE)] }
}
