// What the picked mode's limits look like on the charts (limits.rs holds their numbers): builds plain data from `Usage`
// and delegates the drawing to `prw_ui::weekchart::WeekChart`.
use crate::dayscale::DayScale;
use crate::gatebox::tenth;
use crate::paths::Paths;
use crate::read::{list, num, points};
use crate::reader::usage::Usage;
use crate::theme::{AMBER, BUILDS, GREEN, RED};
use crate::weekchart::WeekChart;
use egui_plot::PlotUi;
use serde_json::Value;

pub use prw_ui::weekchart::AxisTag as Tag;

/// Builds limit marks and axis tags from `Usage`
pub struct LimitMarks;

impl LimitMarks {
    /// The limits of the mode on a day of the Day view, cut to the day's height `high`
    pub fn day(p: &mut PlotUi<'_>, d: &Value, high: f64, lit: Option<&str>) {
        let floor = num(d, "floor");
        let pause = DayScale::runs(&points(&d["pause"]), floor, high);
        let go_on = DayScale::runs(&points(&d["go_on"]), floor, high);
        prw_ui::weekchart::WeekChart::day_limits(p, &pause, &go_on, lit);
    }

    /// One tag for each limit line the mode has, at now's x
    pub fn tags(u: &Usage) -> Vec<Tag> {
        let Some(now) = WeekChart::series(u, "points").last().map(|p| p[0]) else {
            return vec![];
        };
        let l = &u.chart["limits"];
        let mut all = vec![];
        for (key, colour) in [("pause", AMBER), ("go_on", GREEN)] {
            let path = points(&l[key]);
            if path
                .first()
                .zip(path.last())
                .is_some_and(|(a, b)| a[0] <= now && now <= b[0])
            {
                let y = Paths(&path).height_at(now);
                all.push(Tag {
                    words: format!("{} %", tenth(y)),
                    colour,
                    y,
                });
            }
        }
        let step = list(&u.chart["steps"])
            .iter()
            .find(|s| num(s, "from") <= now && now < num(s, "to"));
        if let Some(s) = step {
            all.push(Tag {
                words: format!("{} %", tenth(num(s, "y"))),
                colour: RED,
                y: num(s, "y"),
            });
        }
        let piece = list(&u.chart["plan"]["line"])
            .iter()
            .map(points)
            .find(|q| {
                q.first()
                    .zip(q.last())
                    .is_some_and(|(a, b)| a[0] <= now && now <= b[0])
            });
        if let Some(q) = piece {
            let y = Paths(&q).height_at(now);
            all.push(Tag {
                words: format!("{} %", tenth(y)),
                colour: BUILDS,
                y,
            });
        }
        all
    }
}
