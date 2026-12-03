use crate::cmds::usage::figures::Figures as Line;
use crate::pause::PauseLine;
use crate::reader::gaterule::Mode;
use crate::reader::usage::Usage;

pub struct GateNow {
    pub on: bool,
    pub waits: bool,
}

impl GateNow {
    pub fn of(u: &Usage, l: &Line) -> GateNow {
        let used = u.used().unwrap_or(0.0);
        let mode = u.gate.mode;
        match mode {
            Mode::Workdays => GateNow {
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
        }
    }

    fn leading(s: &str) -> f64 {
        let end = s
            .trim_start()
            .find(|c: char| !(c.is_ascii_digit() || c == '.'))
            .unwrap_or(s.trim_start().len());
        s.trim_start()[..end].parse().unwrap_or(0.0)
    }

    pub fn ahead(l: &Line) -> f64 {
        if l.pace.contains("ahead") {
            GateNow::leading(&l.pace)
        } else {
            0.0
        }
    }

    fn behind(l: &Line) -> f64 {
        if l.pace.contains("behind") || l.pace.contains("to spare") {
            GateNow::leading(&l.pace)
        } else {
            0.0
        }
    }

    fn over_pause(u: &Usage, l: &Line) -> bool {
        let cal = l.calendar.unwrap_or(0.0);
        GateNow::ahead(l) - GateNow::behind(l) - (PauseLine::point(u, cal) - cal) > 0.005
    }
}
