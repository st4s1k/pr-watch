// The usage gate's look at the week (twin of usage/watch.ts, and words.ts looked() and pace()): the numbers the old pace
// words held (`Pace`). Whether builds wait is the pause line's (pause.rs) in calendar mode and the builds' own look's
// (builds.rs) in budget, rate, auto and auto (daily) mode; figures.rs puts the numbers in the figures.
use super::builds::Builds;
use super::lines::{Track, DAY_SECS};
use super::logs::Row;
use super::pause::Pause;
use super::World;
use crate::reader::gaterule::{Gate, Mode};

/// The pace words' numbers: the week against the pace line, the gate's times and the builds' own use
#[derive(Default, Debug)]
pub struct Pace {
    pub calendar: f64,
    pub pace: String,
    pub back: Option<i64>,
    pub opens: Option<i64>,
    pub free: bool,
    pub builds: Option<f64>,
    pub from: Option<f64>,
    pub allowed: Option<f64>,
    pub day: Option<f64>,
    pub day_rate: Option<f64>,
    pub no_limit: bool, // auto: the builds are free from the free moment on
}

impl Pace {
    /// A number to one decimal as Python rounds it
    pub fn r1(x: f64) -> f64 {
        format!("{x:.1}").parse().unwrap_or(x)
    }

    /// The week against the line in words: "on pace" (under 0.1 %), "2.3 % ahead" or "3.0 % to spare"; the two numbers shown, one
    /// decimal each, taken apart (the maintainer, 2026-10-20), so what is said adds up
    pub fn side(used: f64, cal: f64) -> String {
        let gap = Pace::r1(Pace::r1(used) - Pace::r1(cal));
        if gap.abs() < 0.1 {
            "on pace".to_string()
        } else {
            format!(
                "{:.1} % {}",
                gap.abs(),
                if gap > 0.0 { "ahead" } else { "to spare" }
            )
        }
    }

    /// The week's use against the pace line, then the gate's times (words.ts pace()). `drop`: how far the pause line is dropped
    /// while waiting for the resume line (calendar mode); `builds`: the builds' own use against their line
    fn fields(
        w: &World,
        g: &Gate,
        used: f64,
        week_reset: i64,
        now: i64,
        points: f64,
        builds: Option<&Builds>,
        drop: f64,
    ) -> Pace {
        let gt = Pause::of(g, used, week_reset, now, points, drop, 0.0);
        let mut p = Pace {
            calendar: Pace::r1(gt.calendar),
            pace: Pace::side(used, gt.calendar),
            back: gt.back,
            opens: Some(gt.opens),
            free: gt.free,
            ..Pace::default()
        };
        let Some(b) = builds else { return p };
        let autos = b.mode.is_auto();
        let top = Builds::top(b.mode, b.g, now, week_reset, b.work, &w.tz);
        let bg = b.track.gate(
            b.own,
            used,
            now,
            if autos { week_reset } else { gt.opens },
            0.0,
            top,
        );
        let (y0, per_sec) = match &b.track {
            Track::Line(l) => (l.y0, l.per_sec),
            Track::Curve(_) => (0.0, 0.0),
        };
        if b.mode == Mode::AutoDaily {
            let from = b.day_from.unwrap_or(y0); // a day's numbers, though pace pieces come each hour
            (p.builds, p.from, p.allowed) = (
                Some(Pace::r1(b.own - from)),
                Some(Pace::r1(from)),
                Some(Pace::r1(bg.line - from)),
            );
        } else {
            p.builds = Some(Pace::r1(b.own));
            if matches!(b.mode, Mode::Auto | Mode::Rate) {
                p.allowed = Some(Pace::r1(bg.line)); // the curve or the rate's line now
                p.no_limit = b.mode == Mode::Auto
                    && matches!(&b.track, Track::Curve(c) if c.free.is_some_and(|f| now >= f));
            }
        }
        if b.mode == Mode::AutoDaily {
            (p.day, p.day_rate) = (
                b.work.map(|k| Pace::r1(k.day)),
                Some(Pace::r1(per_sec * DAY_SECS)),
            );
        }
        p.back = bg.back;
        if autos {
            (p.opens, p.free) = (None, false); // no pause to speak of: they keep to the reset
        }
        p
    }

    /// The gate's look by its mode and the numbers of the pace words with it: the calendar's watch() works out the resume line;
    /// budget, rate, auto and auto (daily) look at the builds' own line; whole, workdays and share hold nothing here
    pub fn look(w: &World, g: &Gate, rows: &[Row], used: f64, week_reset: i64, now: i64) -> Pace {
        let points = g.points;
        match g.mode {
            Mode::Calendar => {
                let (p, drop) = Pause::watch(w, g, rows, used, week_reset, now, points);
                Pace::fields(w, g, used, week_reset, now, p, None, drop)
            }
            Mode::Budget | Mode::Rate | Mode::Auto | Mode::AutoDaily => {
                let b = Builds::watch(w, g, rows, used, week_reset, now);
                Pace::fields(
                    w,
                    &Gate::default(),
                    used,
                    week_reset,
                    now,
                    points,
                    Some(&b),
                    0.0,
                )
            }
            Mode::Whole | Mode::Workdays | Mode::Share | Mode::Line => {
                Pace::fields(w, &Gate::default(), used, week_reset, now, 0.0, None, 0.0)
            }
        }
    }
}
