// The Usage card's week chart: builds plain `prw_ui::weekchart::WeekPlot` data from `Usage`, calls `prw_ui::weekchart::WeekChart::show`,
// and handles the devboard's day lighting, click to open the Day view, and hover breakdown.
use crate::gatebox::tenth;
use crate::limitmarks::LimitMarks;
use crate::limits::Limits;
use crate::parts::record;
use crate::paths::Paths;
use crate::read::{list, num, point, points};
use crate::reader::gaterule::Mode;
use crate::reader::usage::Usage;
use crate::theme::{
    regular, semibold, AMBER, BUILDS, GREEN, PRWATCH, RED, SESSIONS, SMALL, TEXT, TEXT2, TEXT3,
    VIOLET,
};
use crate::usage::{money, swatch, Swatch, UsageCard};
use crate::week::WeekAxis;
use crate::Board;
use eframe::egui::{self, Label, RichText, Ui};
use prw_ui::weekchart::{RunOut, WeekChart as SharedWeekChart, WeekPlot};
use serde_json::Value;

const DAY_X: f64 = 100.0 / 7.0;

/// The Usage card's week chart and what its pointer shows
pub struct WeekChart;

impl WeekChart {
    /// What each line is, for the legend over the chart
    pub fn legend(u: &Usage) -> Vec<Swatch> {
        let weeks_line = u.gate.mode == Mode::Line; // the one line of the whole week, and no stop of the builds'
        let mut all = vec![
            Swatch::line("Week used", UsageCard::tone(u).colour()),
            Swatch::line("Builds", BUILDS),
            Swatch::line("PR Watch", PRWATCH),
            Swatch::line("Calendar", TEXT3),
            Swatch::dashed(
                if weeks_line {
                    "Week's line"
                } else {
                    "Builds' line"
                },
                BUILDS,
            ),
        ];
        if !weeks_line {
            all.push(Swatch::dashed("Builds stop", RED));
        }
        all.push(Swatch::dashed("The week allows", TEXT2));
        for (key, name, colour) in [("pause", "Pause", AMBER), ("go_on", "Go on", GREEN)] {
            if !Self::chart(u)["limits"][key].is_null() {
                all.push(Swatch::dashed(name, colour));
            }
        }
        if !Self::chart(u)["limits"]["ring"].is_null() {
            all.push(Swatch::ring("Builds go on", GREEN)); // the ring's own hover name
        }
        if !Self::series(u, "extra").is_empty() {
            all.push(Swatch::line(Self::extra_name(u), VIOLET));
        }
        all
    }

    /// The extra line's name: the account's extra usage with a cap, else a guess
    pub(crate) fn extra_name(u: &Usage) -> &'static str {
        if Self::cap(u).is_some() {
            "Extra usage"
        } else {
            "Past 100 % (estimate)"
        }
    }

    /// The monthly cap in dollars when the extra line is the account's extra usage
    fn cap(u: &Usage) -> Option<f64> {
        u.series().and_then(|s| s.extra_cap)
    }

    /// One course of the week hour by hour: "points" (all use), "builds", "extra" (past 100 %) or "prwatch"; none while the
    /// series is not read
    pub(crate) fn series(u: &Usage, key: &str) -> Vec<[f64; 2]> {
        u.series().map_or(vec![], |s| match key {
            "points" => s.points.clone(),
            "builds" => s.builds.clone(),
            "extra" => s.extra.clone(),
            _ => s.prwatch.clone(),
        })
    }

    /// The chart's own numbers (room, steps, plan, days): the window's JSON, made by chart.rs
    fn chart(u: &Usage) -> &Value {
        &u.chart
    }

    /// Where the week runs out at this week's pace, the same path the Day view draws; none before the chart's numbers,
    /// and when it lasts to the reset
    pub fn runs_out(u: &Usage) -> Option<f64> {
        Self::chart(u)["out"].as_f64()
    }

    /// Where builds stop for the share you keep, as one path: across each step, up to the next at its end
    fn staircase(u: &Usage) -> Vec<[f64; 2]> {
        list(&Self::chart(u)["steps"])
            .iter()
            .flat_map(|s| [[num(s, "from"), num(s, "y")], [num(s, "to"), num(s, "y")]])
            .collect()
    }

    /// Today's share of the week: a piece from today's first hour at what was used by then to the next day's first hour
    pub fn allowed_piece(u: &Usage) -> Option<[[f64; 2]; 2]> {
        let day = list(&Self::chart(u)["days"])
            .iter()
            .find(|d| d["today"].as_bool() == Some(true))?;
        let (start, end) = (point(&day["allowed"][0])?, point(&day["allowed"][1])?);
        let base = num(day, "base");
        Some([[start[0], base], [end[0], base + end[1]]])
    }

    /// The day the chart offers at `x`: the week's first to the one that holds now
    fn day_at(u: &Usage, x: f64) -> Option<&Value> {
        list(&Self::chart(u)["days"])
            .iter()
            .find(|d| x >= num(d, "from") && x < num(d, "to").min(100.0))
    }

    /// "Tue 27 Oct" for a day the chart offers
    pub fn day_name(u: &Usage, day: &Value) -> String {
        let d = ((num(day, "from") + 0.01) / DAY_X).floor() as i64;
        WeekAxis::date(u.pace_line.as_ref().map_or("", |l| l.from.as_str()), d)
    }

    pub fn week(ui: &mut Ui, b: &mut Board, u: &Usage) {
        let chart = Self::chart(u);
        let plan = &chart["plan"];
        let limits = &chart["limits"];
        let lit = ui
            .ctx()
            .data(|d| d.get_temp::<f64>(Self::lit_id()))
            .and_then(|x| Self::day_at(u, x).cloned());
        let plan_lines = list(&plan["line"])
            .iter()
            .map(|piece| points(piece).into_iter().filter(|q| q[0] >= 0.0).collect())
            .collect();
        let extra = Self::series(u, "extra");
        let extra_label = (!extra.is_empty()).then(|| {
            Self::cap(u).map_or_else(|| WeekAxis::when(100.0), |c| format!("{} cap", money(c)))
        });
        let plot = WeekPlot {
            id: "week",
            top: Limits::top(u),
            week_colour: UsageCard::tone(u).colour(),
            day_marks: WeekAxis::days(),
            lit_day: lit
                .as_ref()
                .map(|d| [num(d, "from").max(0.0), num(d, "to").min(100.0)]),
            staircase: Self::staircase(u),
            plan_lines,
            week_line: points(&chart["week_line"]),
            quiet_from: limits["quiet"].as_f64(),
            free_at: limits["free"].as_f64(),
            pause_line: points(&limits["pause"]),
            go_on_line: points(&limits["go_on"]),
            ring: point(&limits["ring"]),
            extra,
            extra_label,
            allowed: Self::allowed_piece(u),
            prwatch: Self::series(u, "prwatch"),
            builds: Self::series(u, "builds"),
            used: Self::series(u, "points"),
            ahead: points(&chart["zig"]),
            wait_dot: point(&plan["dot"]),
            run_out: Self::runs_out(u).map(|x| RunOut {
                x,
                label: WeekAxis::when(x),
            }),
            lit_line: Limits::lit(ui.ctx()),
            tags: LimitMarks::tags(u),
        };
        let outcome = SharedWeekChart::show(ui, &plot);
        let rect = outcome.response.rect;
        record(ui, "WEEK CHART", rect, rect);
        let at = outcome.hover;
        // the day under the pointer is lit in the next frame: the chart is drawn before the pointer is read
        let hovered = at.and_then(|at| Self::day_at(u, at.x).map(|_| at.x));
        let was = ui
            .ctx()
            .data(|d| d.get_temp::<f64>(Self::lit_id()))
            .and_then(|x| Self::day_at(u, x).map(|d| num(d, "start")));
        let is = hovered.and_then(|x| Self::day_at(u, x).map(|d| num(d, "start")));
        ui.ctx().data_mut(|d| match hovered {
            Some(x) => {
                d.insert_temp(Self::lit_id(), x);
            }
            None => {
                d.remove::<f64>(Self::lit_id());
            }
        });
        if was != is {
            ui.ctx().request_repaint();
        }
        if let Some(at) = at {
            let day = Self::day_at(u, at.x).cloned();
            if outcome.response.clicked() {
                if let Some(d) = &day {
                    b.day = Some(num(d, "start") as i64);
                    b.picks.insert("chart".into(), "Day".into());
                }
            }
            outcome
                .response
                .on_hover_ui_at_pointer(|ui| Self::hover(ui, u, at.x, day.as_ref()));
        }
    }

    fn lit_id() -> egui::Id {
        egui::Id::unique("board-window-week-day-lit")
    }

    /// The pointer's day, when the chart offers it: its use against what the week allowed it and who used how much; then
    /// the hour under the pointer: when, and each line's value in its colour
    pub fn hover(ui: &mut Ui, u: &Usage, x: f64, day: Option<&Value>) {
        if let Some(d) = day {
            Self::day_split(ui, u, d);
            ui.separator();
        }
        let at = |k| {
            Self::series(u, k)
                .into_iter()
                .min_by(|a, b| (a[0] - x).abs().total_cmp(&(b[0] - x).abs()))
        };
        let Some(p) = at("points").filter(|p| (p[0] - x).abs() < 1.0) else {
            ui.add(
                Label::new(
                    RichText::new(WeekAxis::when(x))
                        .font(semibold(SMALL))
                        .color(TEXT),
                )
                .extend(),
            ); // one line
            return;
        };
        let y = |k| at(k).map(|q| q[1]).unwrap_or(0.0);
        ui.add(
            Label::new(
                RichText::new(WeekAxis::when(p[0]))
                    .font(semibold(SMALL))
                    .color(TEXT),
            )
            .extend(),
        );
        egui::Grid::new("chart point")
            .num_columns(2)
            .spacing([12.0, 2.0])
            .show(ui, |ui| {
                let yours = (p[1] - y("builds") - y("prwatch")).max(0.0); // the week's use that is neither
                let mut rows = vec![
                    (
                        "Week used",
                        format!("{:.1} %", p[1]),
                        UsageCard::tone(u).colour(),
                    ),
                    ("Builds", format!("{:.1} %", y("builds")), BUILDS),
                    ("Your sessions", format!("{yours:.1} %"), SESSIONS),
                    ("PR Watch", format!("{:.1} %", y("prwatch")), PRWATCH),
                ];
                rows.extend(Self::extra_row(u, x));
                rows.extend(Self::reset_row(u, x).map(|levels| ("Reset", levels, TEXT2)));
                rows.extend(Self::limit_rows(u, x));
                for (name, value, colour) in rows {
                    ui.label(RichText::new(name).font(regular(SMALL)).color(colour));
                    ui.label(RichText::new(value).font(semibold(SMALL)).color(TEXT));
                    ui.end_row();
                }
            });
        if day.is_some() {
            ui.label(
                RichText::new("Click to open this day")
                    .font(regular(SMALL))
                    .color(TEXT3),
            );
        }
    }

    /// The extra usage at `x` (the level of the step the line is at there), "$12.40 of $50 cap · 25 %"; none with no cap
    fn extra_row(u: &Usage, x: f64) -> Option<(&'static str, String, egui::Color32)> {
        let cap = Self::cap(u)?;
        let line = Self::series(u, "extra");
        let (first, last) = (line.first()?, line.last()?);
        if x < first[0] || x > last[0] {
            return None;
        }
        let level = line.iter().take_while(|p| p[0] <= x).last()?[1]; // a step: the level after it
        let spent = (level - 100.0).max(0.0);
        Some((
            "Extra usage",
            format!(
                "{} of {} cap · {spent:.0} %",
                money(spent / 100.0 * cap),
                money(cap)
            ),
            VIOLET,
        ))
    }

    /// The reset within 1 % of the week of `x`: the week's level before and after it, "80 % to 32 %"
    fn reset_row(u: &Usage, x: f64) -> Option<String> {
        let fall = u.series()?.falls.iter().find(|f| (f.x - x).abs() < 1.0)?;
        Some(format!(
            "{}{:.0} % to {:.0} %",
            if fall.estimate { "≈ " } else { "" },
            fall.before,
            fall.after
        ))
    }

    /// The mode's limits at `x`, one row each: the line's height with the setting it comes from
    fn limit_rows(u: &Usage, x: f64) -> Vec<(&'static str, String, egui::Color32)> {
        let (l, g) = (&u.chart["limits"], &u.gate);
        let at = |key: &str| {
            Some(points(&l[key])).filter(|p| {
                p.first()
                    .zip(p.last())
                    .is_some_and(|(a, b)| a[0] <= x && x <= b[0])
            })
        };
        let mut rows = vec![];
        if let Some(path) = at("pause") {
            rows.push((
                "Pause",
                format!(
                    "{} % · Ahead at most {} %",
                    tenth(Paths(&path).height_at(x)),
                    tenth(g.points)
                ),
                AMBER,
            ));
        }
        if let Some(path) = at("go_on") {
            rows.push((
                "Go on",
                format!(
                    "{} % · Lower to go on {} %",
                    tenth(Paths(&path).height_at(x)),
                    tenth(g.gap)
                ),
                GREEN,
            ));
        }
        if let Some(from) = l["quiet"].as_f64() {
            rows.push(("No pause", format!("from {}", WeekAxis::when(from)), TEXT2));
        }
        if let Some(from) = l["free"].as_f64() {
            rows.push(("No limit", format!("from {}", WeekAxis::when(from)), TEXT2));
        }
        if let Some(ring) = point(&l["ring"]) {
            rows.push(("Builds go on", WeekAxis::when(ring[0]), GREEN));
        }
        rows
    }

    /// A day's use, "11.3 % used, 2.4 % under the 13.7 % allowed", and who used how much
    pub fn day_split(ui: &mut Ui, u: &Usage, d: &Value) {
        let used = d["who"]["total"]["all"]
            .as_f64()
            .or_else(|| points(&d["used"]).last().map(|p| p[1]))
            .unwrap_or(0.0);
        let allowed = point(&d["allowed"][1]).map(|p| p[1]).unwrap_or(0.0);
        let (diff, over) = ((used - allowed).abs(), used > allowed);
        ui.label(
            RichText::new(Self::day_name(u, d))
                .font(semibold(SMALL))
                .color(TEXT),
        );
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.label(
                RichText::new(format!("{used:.1} % used,"))
                    .font(regular(SMALL))
                    .color(TEXT2),
            );
            let (words, colour) = if over {
                ("over", AMBER)
            } else {
                ("under", GREEN)
            };
            ui.label(
                RichText::new(format!("{diff:.1} % {words}"))
                    .font(semibold(SMALL))
                    .color(colour),
            );
            ui.label(
                RichText::new(format!("the {allowed:.1} % allowed"))
                    .font(regular(SMALL))
                    .color(TEXT2),
            );
        });
        let total = &d["who"]["total"];
        egui::Grid::new(("day split", num(d, "start") as i64))
            .num_columns(2)
            .spacing([12.0, 2.0])
            .show(ui, |ui| {
                for (name, key, colour) in [
                    ("Builds", "builds", BUILDS),
                    ("Your sessions", "sessions", SESSIONS),
                    ("PR Watch", "prwatch", PRWATCH),
                ] {
                    ui.horizontal(|ui| {
                        swatch(ui, &Swatch::band(name, colour));
                        ui.label(RichText::new(name).font(regular(SMALL)).color(TEXT2));
                    });
                    ui.label(
                        RichText::new(format!("{:.1} %", num(total, key)))
                            .font(semibold(SMALL))
                            .color(TEXT),
                    );
                    ui.end_row();
                }
            });
    }
}
