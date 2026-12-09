use super::logs::Row;
use super::pause::Pause;
use super::week::WeekAt;
use super::World;
use crate::reader::gaterule::{Gate, Mode};

#[derive(Default, Debug)]
pub struct Pace {
    pub calendar: f64,
    pub words: String,
    pub back: Option<i64>,
    pub opens: Option<i64>,
    pub free: bool,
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

    fn fields(g: &Gate, at: WeekAt, (points, drop): (f64, f64), follow: Option<[f64; 2]>) -> Pace {
        let used = at.used;
        let gt = Pause::of(g, at, points, drop, 0.0, follow);
        Pace {
            calendar: Pace::r1(gt.calendar),
            words: Pace::side(used, gt.calendar),
            back: gt.back,
            opens: Some(gt.opens),
            free: gt.free,
        }
    }

    pub fn look(w: &World, g: &Gate, rows: &[Row], used: f64, week_reset: i64, now: i64) -> Pace {
        let at = WeekAt {
            used,
            reset: week_reset,
            now,
        };
        match g.mode {
            Mode::Calendar => {
                let effective = crate::spend::effective_points(g, now);
                let walk = Pause::walk(w, rows, used, week_reset, now);
                let (p, drop) = Pause::watch(w, g, &walk, week_reset, effective);
                let follow = Pause::anchor(w, g, &walk, week_reset, now);
                Pace::fields(g, at, (p, drop), follow)
            }
            Mode::Whole | Mode::Workdays => Pace::fields(&Gate::default(), at, (0.0, 0.0), None),
        }
    }
}
