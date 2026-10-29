// The Usage card's week as a chart (egui_plot), Monday to Monday: what is used so far as a line and the area under it
// in the week's tone, the builds' own use and PR Watch's, the calendar's diagonal. The gate as the terminal board's
// weekchart.ts draws it in auto (daily), from its model's numbers (the read's usage.chart): where builds stop for the
// share you keep, a red staircase that steps up at each work day's end; the builds' line in its daily pieces, blue and
// dashed; the week from now (you and PR Watch at this week's pace, the builds along their line) dotted to the red mark
// where it runs out; while builds wait, a thin amber line from their dot to the green ring where they go on. The
// pointer shows that hour's values; on a day the chart offers (the week's first to today's) it lights that day and
// shows its use by who (the maintainer, 2026-10-29: "there's no hover on day to view usage split by who used what"),
// and a click opens that day in the Day view.
use crate::parts::record;
use crate::read::{list, num, point, points, text};
use crate::theme::{semibold, AMBER, BUILDS, GREEN, LINE, PRWATCH, RAISED, RED, SMALL, TEXT3};
use crate::usage::{tone, Swatch};
use crate::week::{date, days, when};
use crate::Board;
use eframe::egui::{self, vec2, RichText, Ui};
use egui_plot::{
    GridMark, Line, LineStyle, MarkerShape, Plot, PlotPoint, PlotPoints, Points, Span, Text, VLine,
};
use serde_json::Value;

const CHART_HIGH: f32 = 200.0;
const DAY_X: f64 = 100.0 / 7.0;

/// What each line is, for the legend over the chart
pub fn legend(u: &Value) -> Vec<Swatch> {
    vec![
        Swatch::line("Week used", tone(u).colour()),
        Swatch::line("Builds", BUILDS),
        Swatch::line("PR Watch", PRWATCH),
        Swatch::line("Calendar", TEXT3),
        Swatch::dashed("Builds' line", BUILDS),
        Swatch::dashed("Builds stop", RED),
    ]
}

fn series(u: &Value, key: &str) -> Vec<[f64; 2]> {
    points(&u["series"][key])
}

/// Where the week runs out: at this week's pace, the builds along their line (the terminal board's model); before
/// the chart's numbers, at this week's pace so far; none before the reset
pub fn runs_out(u: &Value) -> Option<f64> {
    let plan = &u["chart"]["plan"];
    if plan.is_object() {
        return plan["out"].as_f64();
    }
    let now = *series(u, "points").last()?;
    let x = now[0] * 100.0 / now[1].max(1e-6);
    (x < 100.0).then_some(x)
}

/// Where builds stop for the share you keep, as one path: across each step, up to the next at its end
fn staircase(u: &Value) -> Vec<[f64; 2]> {
    list(&u["chart"]["steps"])
        .iter()
        .flat_map(|s| [[num(s, "from"), num(s, "y")], [num(s, "to"), num(s, "y")]])
        .collect()
}

/// The day the chart offers at `x`: the week's first to the one that holds now
fn day_at(u: &Value, x: f64) -> Option<&Value> {
    list(&u["chart"]["days"])
        .iter()
        .find(|d| x >= num(d, "from") && x < num(d, "to").min(100.0))
}

/// "Tue 27 Oct" for a day the chart offers
pub fn day_name(u: &Value, day: &Value) -> String {
    let d = ((num(day, "from") + 0.01) / DAY_X).floor() as i64;
    date(text(&u["pace_line"], "from"), d)
}

pub fn week(ui: &mut Ui, b: &mut Board, u: &Value) {
    let marks = days();
    let week = tone(u).colour();
    let used = series(u, "points");
    let now = used.last().copied();
    let out = runs_out(u);
    let plan = &u["chart"]["plan"];
    let lit = ui
        .ctx()
        .data(|d| d.get_temp::<f64>(lit_id()))
        .and_then(|x| day_at(u, x).cloned());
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
        .y_axis_min_width(36.0)
        .include_x(0.0)
        .include_x(100.0)
        .include_y(0.0)
        .include_y(100.0)
        .set_margin_fraction(vec2(0.0, 0.04))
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
            days()
                .iter()
                .find(|(x, _)| (x - m.value).abs() < 0.01)
                .map(|d| d.1.to_string())
                .unwrap_or_default()
        })
        .y_axis_formatter(|m, _| format!("{:.0} %", m.value))
        .show(ui, |p| {
            let line = |pts: Vec<[f64; 2]>| Line::new("", PlotPoints::from(pts)).allow_hover(false);
            if let Some(d) = &lit {
                p.span(
                    Span::new("", num(d, "from").max(0.0)..=num(d, "to").min(100.0)).fill(RAISED),
                );
            }
            p.line(
                line(vec![[0.0, 0.0], [100.0, 100.0]])
                    .color(TEXT3.gamma_multiply(0.7))
                    .width(1.0),
            );
            p.line(
                line(staircase(u))
                    .color(RED.gamma_multiply(0.8))
                    .width(1.0)
                    .style(LineStyle::Dashed { length: 4.0 }),
            );
            for piece in list(&plan["line"]) {
                let piece: Vec<[f64; 2]> =
                    points(piece).into_iter().filter(|q| q[0] >= 0.0).collect();
                p.line(
                    line(piece)
                        .color(BUILDS)
                        .width(1.5)
                        .style(LineStyle::Dashed { length: 6.0 }),
                );
            }
            p.line(line(series(u, "prwatch")).color(PRWATCH).width(1.5));
            p.line(line(series(u, "builds")).color(BUILDS).width(1.5));
            p.line(
                line(used.clone())
                    .color(week)
                    .width(2.0)
                    .fill(0.0)
                    .fill_alpha(0.14),
            );
            // the week from now, to the reset or to where it runs out
            let ahead = match points(&plan["path"]) {
                path if path.len() > 1 => path,
                _ => now
                    .map(|[x, y]| {
                        let end = out.unwrap_or(100.0);
                        vec![[x, y], [end, y * end / x.max(1e-6)]]
                    })
                    .unwrap_or_default(),
            };
            p.line(
                line(ahead)
                    .color(week.gamma_multiply(0.7))
                    .width(1.5)
                    .style(LineStyle::Dotted { spacing: 5.0 }),
            );
            waits(p, plan);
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
                        RichText::new(format!("Runs out {}", when(x)))
                            .font(semibold(SMALL))
                            .color(RED),
                    )
                    .anchor(egui::Align2::RIGHT_BOTTOM),
                );
            }
            let at = p.pointer_coordinate();
            if let Some(at) = at {
                if (0.0..=100.0).contains(&at.x) {
                    p.vline(VLine::new("", at.x).color(TEXT3).width(1.0));
                }
            }
            at
        });
    ui.visuals_mut().override_text_color = None;
    let rect = shown.response.rect;
    record(ui, "WEEK CHART", rect, rect);
    let at = shown.inner.filter(|at| (0.0..=100.0).contains(&at.x));
    // the day under the pointer is lit in the next frame: the chart is drawn before the pointer is read
    let hovered = at.and_then(|at| day_at(u, at.x).map(|_| at.x));
    let was = ui
        .ctx()
        .data(|d| d.get_temp::<f64>(lit_id()))
        .and_then(|x| day_at(u, x).map(|d| num(d, "start")));
    let is = hovered.and_then(|x| day_at(u, x).map(|d| num(d, "start")));
    ui.ctx().data_mut(|d| match hovered {
        Some(x) => {
            d.insert_temp(lit_id(), x);
        }
        None => {
            d.remove::<f64>(lit_id());
        }
    });
    if was != is {
        ui.ctx().request_repaint();
    }
    if let Some(at) = at {
        let day = day_at(u, at.x).cloned();
        if shown.response.clicked() {
            if let Some(d) = &day {
                b.day = Some(num(d, "start") as i64);
                b.picks.insert("chart".into(), "Day".into());
            }
        }
        shown
            .response
            .on_hover_ui_at_pointer(|ui| crate::weektip::hover(ui, u, at.x, day.as_ref()));
    }
}

fn lit_id() -> egui::Id {
    egui::Id::unique("board-window-week-day-lit")
}

/// While builds wait: the thin amber line from their dot to where they go on, a green ring and mark there; their
/// dot in blue
fn waits(p: &mut egui_plot::PlotUi<'_>, plan: &Value) {
    let Some(dot) = point(&plan["dot"]) else {
        return;
    };
    if let Some([x, y]) = point(&plan["back"]).filter(|_| plan["waits"].as_bool() == Some(true)) {
        p.line(
            Line::new("", PlotPoints::from(vec![dot, [x, dot[1]]]))
                .color(AMBER)
                .width(1.0)
                .allow_hover(false),
        );
        p.vline(
            VLine::new("", x)
                .color(GREEN.gamma_multiply(0.8))
                .width(1.0)
                .style(LineStyle::Dashed { length: 4.0 }),
        );
        p.points(
            Points::new("", vec![[x, y]])
                .shape(MarkerShape::Circle)
                .radius(5.0)
                .filled(false)
                .color(GREEN),
        );
    }
    p.points(
        Points::new("", vec![dot])
            .shape(MarkerShape::Circle)
            .radius(3.0)
            .filled(true)
            .color(BUILDS),
    );
}
