use crate::gatebox::tenth;
use crate::paths::Paths;
use crate::reader::usage::Usage;
use crate::snapshot::Snapshot;
use crate::weekchart::WeekChart;
use prw_ui::theme::Palette;

pub use prw_ui::weekchart::AxisTag as Tag;

pub struct LimitMarks;

impl LimitMarks {
    pub fn tags(u: &Usage, t: &Palette) -> Vec<Tag> {
        let Some(now) = WeekChart::series(u, "points").last().map(|p| p[0]) else {
            return vec![];
        };
        let l = &u.chart["limits"];
        let mut all = vec![];
        for (key, name, colour) in [
            ("pause", "Pause", t.violet_mark),
            ("go_on", "Builds go on", t.green_mark),
        ] {
            let path = Snapshot::points(&l[key]);
            if path
                .first()
                .zip(path.last())
                .is_some_and(|(a, b)| a[0] <= now && now <= b[0])
            {
                let y = Paths(&path).height_at(now);
                all.push(Tag {
                    words: format!("{name} {} %", tenth(y)),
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
                words: format!("Builds stop {} %", tenth(Snapshot::num(s, "y"))),
                colour: t.red_mark,
                y: Snapshot::num(s, "y"),
            });
        }
        if let Some(y) = u.chart["week_room"]["y"].as_f64() {
            all.push(Tag {
                words: u.chart["week_room"]["words"]
                    .as_str()
                    .unwrap_or_default()
                    .to_string(),
                colour: t.mark(t.builds),
                y,
            });
        }
        all
    }
}
