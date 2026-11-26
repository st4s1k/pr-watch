use super::builds::Builds;
use super::lines::{Track, DAY_SECS};
use super::logs::Row;
use super::pause::Pause;
use super::week::WeekAt;
use super::World;
use crate::reader::gaterule::{Gate, Mode};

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
    pub no_limit: bool,
}

impl Pace {
    pub fn r1(x: f64) -> f64 {
        format!("{x:.1}").parse().unwrap_or(x)
    }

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

    fn fields(
        w: &World,
        g: &Gate,
        WeekAt { used, reset, now }: WeekAt,
        points: f64,
        builds: Option<&Builds>,
        drop: f64,
    ) -> Pace {
        let gt = Pause::of(g, used, reset, now, points, drop, 0.0);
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
        let top = Builds::top(b.mode, b.g, now, reset, b.work, &w.tz);
        let bg = b.track.gate(
            b.own,
            used,
            now,
            if autos { reset } else { gt.opens },
            0.0,
            top,
        );
        let (y0, per_sec) = match &b.track {
            Track::Line(l) => (l.y0, l.per_sec),
            Track::Curve(_) => (0.0, 0.0),
        };
        if b.mode == Mode::AutoDaily {
            let from = b.day_from.unwrap_or(y0);
            (p.builds, p.from, p.allowed) = (
                Some(Pace::r1(b.own - from)),
                Some(Pace::r1(from)),
                Some(Pace::r1(bg.line - from)),
            );
        } else {
            p.builds = Some(Pace::r1(b.own));
            if matches!(b.mode, Mode::Auto | Mode::Rate) {
                p.allowed = Some(Pace::r1(bg.line));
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
            (p.opens, p.free) = (None, false);
        }
        p
    }

    pub fn look(w: &World, g: &Gate, rows: &[Row], used: f64, week_reset: i64, now: i64) -> Pace {
        let points = g.points;
        let at = WeekAt {
            used,
            reset: week_reset,
            now,
        };
        match g.mode {
            Mode::Calendar => {
                let (p, drop) = Pause::watch(w, g, rows, used, week_reset, now, points);
                Pace::fields(w, g, at, p, None, drop)
            }
            Mode::Budget | Mode::Rate | Mode::Auto | Mode::AutoDaily => {
                let b = Builds::watch(w, g, rows, used, week_reset, now);
                Pace::fields(w, &Gate::default(), at, points, Some(&b), 0.0)
            }
            Mode::Whole | Mode::Workdays | Mode::Share | Mode::Line => {
                Pace::fields(w, &Gate::default(), at, 0.0, None, 0.0)
            }
        }
    }
}
