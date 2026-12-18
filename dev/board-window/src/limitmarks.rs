use crate::dayscale::DayScale;
use crate::gatebox::tenth;
use crate::paths::Paths;
use crate::reader::usage::Usage;
use crate::snapshot::Snapshot;
use crate::weekchart::WeekChart;
use egui_plot::PlotUi;
use prw_ui::theme::Palette;
use serde_json::Value;

pub use prw_ui::weekchart::AxisTag as Tag;

pub struct LimitMarks;

impl LimitMarks {
    pub fn day(p: &mut PlotUi<'_>, d: &Value, high: f64, lit: Option<&str>) {
        let floor = Snapshot::num(d, "floor");
        let pause = DayScale::runs(&Snapshot::points(&d["pause"]), floor, high);
        let go_on = DayScale::runs(&Snapshot::points(&d["go_on"]), floor, high);
        prw_ui::weekchart::WeekChart::day_limits(p, &pause, &go_on, lit);
    }

    pub fn tags(u: &Usage, t: &Palette) -> Vec<Tag> {
        let Some(now) = WeekChart::series(u, "points").last().map(|p| p[0]) else {
            return vec![];
        };
        let l = &u.chart["limits"];
        let mut all = vec![];
        for (key, colour) in [("pause", t.amber), ("go_on", t.green)] {
            let path = Snapshot::points(&l[key]);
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
        let step = Snapshot::list(&u.chart["steps"])
            .iter()
            .find(|s| Snapshot::num(s, "from") <= now && now < Snapshot::num(s, "to"));
        if let Some(s) = step {
            all.push(Tag {
                words: format!("{} %", tenth(Snapshot::num(s, "y"))),
                colour: t.red,
                y: Snapshot::num(s, "y"),
            });
        }
        if let Some(y) = u.chart["week_room"]["y"].as_f64() {
            all.push(Tag {
                words: u.chart["week_room"]["words"]
                    .as_str()
                    .unwrap_or_default()
                    .to_string(),
                colour: t.builds,
                y,
            });
        }
        all
    }
}
