// What the usage gate does now, for /progress's Usage line (usagewords.rs): whether it is on and whether builds wait, and the
// points the week runs ahead of or behind the calendar, from the figures line's words.
use crate::budget::allowed_of;
use crate::cmds::usage::figures::Figures as Line;
use crate::pause::PauseLine;
use crate::reader::gaterule::Mode;
use crate::reader::usage::Usage;
use jiff::tz::TimeZone;

/// What the gate does now: whether it is on (the pause line or the builds' own line holds) and whether builds wait now
pub struct GateNow {
    pub on: bool,
    pub waits: bool,
}

impl GateNow {
    pub fn of(u: &Usage, l: &Line, tz: &TimeZone) -> GateNow {
        let used = u.used().unwrap_or(0.0);
        let mode = u.gate.mode;
        match mode {
            Mode::Budget | Mode::Rate | Mode::Auto | Mode::AutoDaily => {
                let allowed = allowed_of(u, tz);
                let stop = if mode == Mode::AutoDaily {
                    crate::gate::keep_line(u)
                } else {
                    None
                };
                let over = u.held.is_some()
                    || allowed.is_some_and(|a| GateNow::builds(u) > a)
                    || stop.is_some_and(|s| used > s);
                GateNow {
                    on: true,
                    waits: (matches!(mode, Mode::Auto | Mode::AutoDaily) || !l.free) && over,
                }
            }
            Mode::Workdays | Mode::Share => GateNow {
                on: false,
                waits: crate::gate::keep_line(u).is_some_and(|line| used > line),
            },
            Mode::Calendar => {
                let pause = l.calendar.map(|cal| PauseLine::mark(u, cal));
                let pauses = !l.free && pause.is_some_and(|p| p <= 100.0);
                GateNow {
                    on: true,
                    waits: pauses && GateNow::over_pause(u, l),
                }
            }
            Mode::Whole => GateNow {
                on: false,
                waits: false,
            },
            Mode::Line => GateNow {
                on: true,
                waits: u.held.is_some(),
            }, // the gate's own hold says it
        }
    }

    /// The first number of a text, 0 when it starts with none: JavaScript's parseFloat
    fn leading(s: &str) -> f64 {
        let end = s
            .trim_start()
            .find(|c: char| !(c.is_ascii_digit() || c == '.'))
            .unwrap_or(s.trim_start().len());
        s.trim_start()[..end].parse().unwrap_or(0.0)
    }

    /// How far ahead of the calendar the week runs, in points (0 on pace or behind)
    pub fn ahead(l: &Line) -> f64 {
        if l.pace.contains("ahead") {
            GateNow::leading(&l.pace)
        } else {
            0.0
        }
    }

    /// How far under it, in points (0 on pace or ahead); the pace says "to spare", old state files "behind"
    fn behind(l: &Line) -> f64 {
        if l.pace.contains("behind") || l.pace.contains("to spare") {
            GateNow::leading(&l.pace)
        } else {
            0.0
        }
    }

    /// Whether the week is over the pause line now, by the points it is ahead (behind: under 0), to the hundredth
    fn over_pause(u: &Usage, l: &Line) -> bool {
        let cal = l.calendar.unwrap_or(0.0);
        GateNow::ahead(l) - GateNow::behind(l) - (PauseLine::point(u, cal) - cal) > 0.005
    }

    /// The builds' own use so far, % of the week, from the line's words; 0 when it did not say it
    pub fn builds(u: &Usage) -> f64 {
        u.builds().unwrap_or(0.0)
    }
}
