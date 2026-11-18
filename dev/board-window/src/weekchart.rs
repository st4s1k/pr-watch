// The Usage card's week as a chart (egui_plot), Monday to Monday: what is used so far as a line and the area under it
// in the week's tone, the builds' own use and PR Watch's, the calendar's diagonal. The gate as the terminal board's
// weekchart.ts draws it in auto (daily), from the window's own numbers (usage.chart): where builds stop for the
// share you keep, a red staircase that steps up at each work day's end; the builds' line in its daily pieces, blue and
// dashed; the week from now (you and PR Watch at this week's pace, the builds along their line) dotted to the red mark
// where it runs out; while builds wait, a thin amber line from their dot to the green ring where they go on. The
// pointer shows that hour's values; on a day the chart offers (the week's first to today's) it lights that day and
// shows its use by who (the maintainer, 2026-10-29: "there's no hover on day to view usage split by who used what"),
// and a click opens that day in the Day view. Across the chart runs a dashed line at the pointer's height, in the
// week's colour, and its value is written on the percent axis (the maintainer, 2026-10-31: "the line showing
// percentage follows the horizontal axis not vertical") (the maintainer, 2026-10-30: "I want a horizontal
// line, let it be week used color red/green depending, dashed, whole chart width length, showing the hovered
// vertical percentage value in the week used color in the percentages axis") (the maintainer, 2026-11-02: "don't lock
// horizontal usage line indicator at 100, but also don't let it expand the horizontal axis to infinity, let it cover
// all visible range").
use crate::area::Area;
use crate::limitmarks;
use crate::limits::Limits;
use crate::parts::record;
use crate::read::{list, num, point, points};
use crate::reader::gaterule::Mode;
use crate::reader::usage::Usage;
use crate::theme::{regular, semibold, AMBER, BUILDS, CONTROL_CORNER, GREEN, LINE, PRWATCH, RAISED, RED, SESSIONS, SMALL, TEXT, TEXT2, TEXT3, VIOLET};
use crate::usage::{swatch, tone, Swatch};
use crate::gatebox::tenth;
use crate::paths::Paths;
use crate::week::WeekAxis;
use crate::Board;
use eframe::egui::{
    self, pos2, vec2, Color32, CornerRadius, Label, Rect, RichText, Stroke, StrokeKind, Ui,
};
use egui_plot::{
    GridMark, Line, LineStyle, MarkerShape, Plot, PlotPoint, PlotPoints, Points, Span, Text,
    HLine, VLine,
};
use serde_json::Value;
use std::cell::Cell;

const CHART_HIGH: f32 = 200.0;
const DAY_X: f64 = 100.0 / 7.0;
/// The percent axis's width, as "100 %" makes it: the plot keeps its width when the pointer's number takes that one's place
const AXIS: f32 = 46.0;
/// How near a number on the axis is to the pointer's, in %, before it is left out: about their half heights together
const NEAR: f64 = 10.0;

/// The Usage card's week chart and what its pointer shows
pub struct WeekChart;

impl WeekChart {
    /// What each line is, for the legend over the chart
    pub fn legend(u: &Usage) -> Vec<Swatch> {
        let weeks_line = u.gate.mode == Mode::Line; // the one line of the whole week, and no stop of the builds' (the stop is the reset)
        let mut all = vec![
            Swatch::line("Week used", tone(u).colour()),
            Swatch::line("Builds", BUILDS),
            Swatch::line("PR Watch", PRWATCH),
            Swatch::line("Calendar", TEXT3),
            Swatch::dashed(if weeks_line { "Week's line" } else { "Builds' line" }, BUILDS),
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
            all.push(Swatch::line("Past 100 %", VIOLET));
        }
        all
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

    /// Where the week runs out at this week's pace, the same path the Day view draws (the terminal board's model); none
    /// before the chart's numbers, and when it lasts to the reset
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

    /// Today's share of the week: a piece from today's first hour at what was used by then to the next day's first hour, that
    /// plus today's share (the Day view's grey dashed "The week allows"); none when no day is today's
    pub fn allowed_piece(u: &Usage) -> Option<[[f64; 2]; 2]> {
        let day = list(&Self::chart(u)["days"]).iter().find(|d| d["today"].as_bool() == Some(true))?;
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
        let marks = WeekAxis::days();
        let week = tone(u).colour();
        let used = Self::series(u, "points");
        let now = used.last().copied();
        let out = Self::runs_out(u);
        let plan = &Self::chart(u)["plan"];
        let ahead = points(&Self::chart(u)["zig"]); // the week from now, to the reset or to where it runs out
        let lit_line = Limits::lit(ui.ctx()); // the line a gate row points at
        let lit_line = lit_line.as_deref();
        let tags = limitmarks::tags(u);
        let tag_at: Vec<f64> = tags.iter().map(|t| t.y).collect();
        let lit = ui
            .ctx()
            .data(|d| d.get_temp::<f64>(Self::lit_id()))
            .and_then(|x| Self::day_at(u, x).cloned());
        // what the week used at the pointer's hour, set while the chart is built, read by the axis drawn after it
        let held = Cell::new(None::<f64>);
        ui.visuals_mut().override_text_color = Some(TEXT3);
        let shown = Plot::new("week")
            .height(CHART_HIGH)
            .show_background(false)
            .allow_drag(false)
            .allow_zoom(false)
            .allow_scroll(false)
            .allow_boxed_zoom(false)
            .allow_double_click_reset(false)
            .show_crosshair(false)
            .grid_color(LINE)
            .y_axis_min_width(AXIS)
            .default_x_bounds(0.0, 100.0)
            .default_y_bounds(0.0, Limits::top(u))
            .reset() // the top follows the week: 104 %, and past 100 % the highest point
            .x_grid_spacer(move |_| {
                marks
                    .iter()
                    .map(|(x, _)| GridMark {
                        value: *x,
                        step_size: 100.0,
                    })
                    .collect()
            })
            .y_grid_spacer(|_| {
                [0.0, 50.0, 100.0]
                    .map(|v| GridMark {
                        value: v,
                        step_size: 50.0,
                    })
                    .to_vec()
            })
            .x_axis_formatter(|m, _| {
                WeekAxis::days()
                    .iter()
                    .find(|(x, _)| (x - m.value).abs() < 0.01)
                    .map(|d| d.1.to_string())
                    .unwrap_or_default()
            })
            .y_axis_formatter(|m, _| match held.get() {
                Some(y) if (y - m.value).abs() < NEAR => String::new(), // the pointer's number goes there
                _ if tag_at.iter().any(|y| (y - m.value).abs() < NEAR) => String::new(), // so does a limit's tag
                _ => Self::percent(m.value),
            })
            .show(ui, |p| {
                let line = |pts: Vec<[f64; 2]>| Line::new("", PlotPoints::from(pts)).allow_hover(false);
                if let Some(d) = &lit {
                    p.span(
                        // see-through, so the grid shows in the day
                        Span::new("", num(d, "from").max(0.0)..=num(d, "to").min(100.0))
                            .fill(Color32::from_white_alpha(22)),
                    );
                }
                p.line(
                    line(vec![[0.0, 0.0], [100.0, 100.0]])
                        .color(TEXT3.gamma_multiply(0.7))
                        .width(1.0),
                );
                p.line(
                    line(Self::staircase(u))
                        .color(RED.gamma_multiply(0.8))
                        .width(if lit_line == Some("steps") { 2.5 } else { 1.0 })
                        .style(LineStyle::Dashed { length: 4.0 }),
                );
                for piece in list(&plan["line"]) {
                    let piece: Vec<[f64; 2]> =
                        points(piece).into_iter().filter(|q| q[0] >= 0.0).collect();
                    p.line(
                        line(piece)
                            .color(BUILDS)
                            .width(if lit_line == Some("builds") { 2.5 } else { 1.5 })
                            .style(LineStyle::Dashed { length: 6.0 }),
                    );
                }
                let week_line = points(&Self::chart(u)["week_line"]); // the week's line, in the line mode only
                if !week_line.is_empty() {
                    p.line(
                        line(week_line)
                            .color(BUILDS)
                            .width(if lit_line == Some("builds") { 2.5 } else { 1.5 })
                            .style(LineStyle::Dashed { length: 6.0 }),
                    );
                }
                limitmarks::week(p, u, lit_line);
                p.hline(
                    HLine::new("", 100.0)
                        .color(RED.gamma_multiply(0.8))
                        .width(1.0)
                        .style(LineStyle::Dashed { length: 4.0 }),
                );
                if let Some(piece) = Self::allowed_piece(u) {
                    p.line(line(piece.to_vec()).color(TEXT2).width(1.5).style(LineStyle::Dashed { length: 6.0 }));
                }
                p.line(line(Self::series(u, "prwatch")).color(PRWATCH).width(1.5));
                p.line(line(Self::series(u, "builds")).color(BUILDS).width(1.5));
                Area::under(p, &used, 0.0, week, 0.14);
                p.line(line(used.clone()).color(week).width(2.0));
                p.line(
                    line(ahead.clone())
                        .color(week.gamma_multiply(0.7))
                        .width(1.5)
                        .style(LineStyle::Dotted { spacing: 5.0 }),
                );
                Self::waits(p, plan);
                if let Some([x, y]) = now {
                    p.points(
                        Points::new("", vec![[x, y]])
                            .shape(MarkerShape::Circle)
                            .radius(4.0)
                            .filled(true)
                            .color(week),
                    );
                }
                if let Some(x) = out {
                    p.vline(
                        VLine::new("", x)
                            .color(RED)
                            .width(1.0)
                            .style(LineStyle::Dashed { length: 4.0 }),
                    );
                    p.text(
                        Text::new(
                            "",
                            PlotPoint::new(x - 0.6, 2.0),
                            RichText::new(format!("Runs out {}", WeekAxis::when(x)))
                                .font(semibold(SMALL))
                                .color(RED),
                        )
                        .anchor(egui::Align2::RIGHT_BOTTOM),
                    );
                }
                // only inside the chart: the plot's own pointer reads the whole window
                let at = p.response().hover_pos().map(|pos| p.plot_from_screen(pos));
                if let Some(at) = at {
                    if (0.0..=100.0).contains(&at.x) {
                        p.vline(VLine::new("", at.x).color(TEXT3).width(1.0));
                        // its value, wherever the pointer is in the chart; the line itself is painted after the plot, as an
                        // HLine would join the plot's bounds and the chart would grow with it
                        held.set(Some(at.y));
                    }
                }
                at
            });
        ui.visuals_mut().override_text_color = None;
        let rect = shown.response.rect;
        record(ui, "WEEK CHART", rect, rect);
        let at = shown.inner.filter(|at| (0.0..=100.0).contains(&at.x));
        // that value again on the percent axis, at the line's height
        if let Some(y) = held.get() {
            let height = shown.transform.position_from_point_y(y);
            // across the chart's whole frame, dashed as egui_plot dashes a LineStyle::Dashed { length: 8.0 }
            let frame = *shown.transform.frame();
            if (frame.top()..=frame.bottom()).contains(&height) {
                let dash = 8.0;
                let line = [pos2(frame.left(), height), pos2(frame.right(), height)];
                let gap = dash * (std::f32::consts::GOLDEN_RATIO - 1.0);
                let shapes = egui::Shape::dashed_line(&line, Stroke::new(1.0, week), dash, gap);
                ui.painter().with_clip_rect(frame).extend(shapes);
            }
            Self::on_axis(ui, rect, height, &Self::percent(y), week, false);
        }
        limitmarks::axis(ui, &shown.transform, tags);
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
            if shown.response.clicked() {
                if let Some(d) = &day {
                    b.day = Some(num(d, "start") as i64);
                    b.picks.insert("chart".into(), "Day".into());
                }
            }
            shown
                .response
                .on_hover_ui_at_pointer(|ui| Self::hover(ui, u, at.x, day.as_ref()));
        }
    }

    fn lit_id() -> egui::Id {
        egui::Id::unique("board-window-week-day-lit")
    }

    /// "43 %": a value on the percent axis, and the one the pointer's line gets there
    fn percent(v: f64) -> String {
        format!("{v:.0} %")
    }

    /// `words` on the percent axis at the screen height `y`, as a trading chart writes its cursor's price: in `colour`, on
    /// the surface a step up and with a hairline of its own, over the axis, where the numbers it would cover are left out
    pub(crate) fn on_axis(ui: &Ui, chart: Rect, y: f32, words: &str, colour: Color32, inside: bool) {
        let paint = ui.painter();
        let galley = paint.layout_no_wrap(words.to_string(), semibold(SMALL), colour);
        let size = galley.size() + vec2(8.0, 2.0);
        let left = if inside { chart.left() + 4.0 } else { chart.left() - size.x - 2.0 }; // inside: a long tag, over the plot's empty left
        let tag = Rect::from_min_size(pos2(left, y - size.y / 2.0), size);
        paint.rect(
            tag,
            CornerRadius::same(CONTROL_CORNER),
            RAISED,
            Stroke::new(1.0, colour),
            StrokeKind::Inside,
        );
        paint.galley(tag.min + vec2(4.0, 1.0), galley, colour);
    }

    /// While builds wait: their dot in blue (when they go on is said once, in the builds' callout)
    fn waits(p: &mut egui_plot::PlotUi<'_>, plan: &Value) {
        let Some(dot) = point(&plan["dot"]) else {
            return;
        };
        p.points(
            Points::new("", vec![dot])
                .shape(MarkerShape::Circle)
                .radius(3.0)
                .filled(true)
                .color(BUILDS),
        );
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
            ui.add(Label::new(RichText::new(WeekAxis::when(x)).font(semibold(SMALL)).color(TEXT)).extend()); // one line
            return;
        };
        let y = |k| at(k).map(|q| q[1]).unwrap_or(0.0);
        ui.add(Label::new(RichText::new(WeekAxis::when(p[0])).font(semibold(SMALL)).color(TEXT)).extend());
        egui::Grid::new("chart point")
            .num_columns(2)
            .spacing([12.0, 2.0])
            .show(ui, |ui| {
                let yours = (p[1] - y("builds") - y("prwatch")).max(0.0); // the week's use that is neither
                let mut rows = vec![
                    ("Week used", format!("{:.1} %", p[1]), tone(u).colour()),
                    ("Builds", format!("{:.1} %", y("builds")), BUILDS),
                    ("Your sessions", format!("{yours:.1} %"), SESSIONS),
                    ("PR Watch", format!("{:.1} %", y("prwatch")), PRWATCH),
                ];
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

    /// The reset within 1 % of the week of `x`: the week's level before and after it, "80 % to 32 %"; "≈ " first when the
    /// levels are worked out from the logs, not read
    fn reset_row(u: &Usage, x: f64) -> Option<String> {
        let fall = u.series()?.falls.iter().find(|f| (f.x - x).abs() < 1.0)?;
        Some(format!("{}{:.0} % to {:.0} %", if fall.estimate { "≈ " } else { "" }, fall.before, fall.after))
    }

    /// The mode's limits at `x`, one row each: the line's height with the setting it comes from, and the moments the quiet
    /// hours, the free time and the ring give
    fn limit_rows(u: &Usage, x: f64) -> Vec<(&'static str, String, egui::Color32)> {
        let (l, g) = (&u.chart["limits"], &u.gate);
        let at = |key: &str| Some(points(&l[key])).filter(|p| p.first().zip(p.last()).is_some_and(|(a, b)| a[0] <= x && x <= b[0]));
        let mut rows = vec![];
        if let Some(path) = at("pause") {
            rows.push(("Pause", format!("{} % · Ahead at most {} %", tenth(Paths(&path).height_at(x)), tenth(g.points)), AMBER));
        }
        if let Some(path) = at("go_on") {
            rows.push(("Go on", format!("{} % · Lower to go on {} %", tenth(Paths(&path).height_at(x)), tenth(g.gap)), GREEN));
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

    /// A day's use, "11.3 % used, 2.4 % under the 13.7 % allowed", and who used how much: the terminal board's day box
    pub fn day_split(ui: &mut Ui, u: &Usage, d: &Value) {
        // the day's use by its climbs (the table's "All"); the level's end less its start only when the day has no who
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
