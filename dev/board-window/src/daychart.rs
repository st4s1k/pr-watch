// The Day view's chart (egui_plot), as the terminal board's daychart.ts draws it: the day's use as three bands, levels from 0 %, by who (the builds at the foot, PR Watch, your sessions on top), a thin line of the card's colour
// on each; the calendar and what the week allowed that day on a ring of that colour; where builds stop (red), the
// builds' line (blue, dashed) and their own use; on the day that holds now the week from now, dotted, and the gate's
// room for the next build as a bar on the dot. Every line is cut to the day's height. Under the bands, in the same plot
// so the hours line up, each hour by who; the pointer shows its hour's use by who.
use crate::area;
use crate::limitmarks;
use crate::dayscale::{hundred, runs, step, steps, y_marks};
use crate::dayview::WHO;
use crate::read::{list, num, point, points};
use crate::theme::{AMBER, BUILDS, GREEN, LINE, PRWATCH, RED, SESSIONS, SURFACE, TEXT2, TEXT3};
use crate::reader::usage::Usage;
use crate::usage::tone;
use crate::week::hour;
use eframe::egui::{self, Ui};
use egui_plot::{
    AxisHints, Bar, BarChart, GridMark, Line, LineStyle, MarkerShape, Plot, PlotPoints, Points, VLine,
};
use egui_plot::HLine;
use serde_json::Value;

const CHART_HIGH: f32 = 230.0;
const Y_LABEL_FULL: f32 = 14.0; // the gap in points from which a Y label is at full colour
const STRIP: f64 = 0.2; // the hours' strip under the bands, as a share of the day's height

pub fn chart(ui: &mut Ui, u: &Usage, d: &Value) {
    let (from, to) = (num(d, "from"), num(d, "to"));
    let high = num(d, "high").max(1.0);
    let hour_x = (to - from) / 24.0;
    let base = num(d, "base");
    let top = hundred(base, high); // the 100 % line, once the day reaches it
    let floor = num(d, "floor"); // the chart's bottom edge, under 0 on a day with a fall
    let marks = y_marks(base, floor, high);
    let labels = marks.clone();
    let tall = high - floor; // the day's height from its floor
    let strip = tall * STRIP;
    let foot = floor - (strip + tall * 0.04);
    let week = tone(u).colour();
    let used = points(&d["used"]);
    let today = d["today"].as_bool() == Some(true);
    ui.visuals_mut().override_text_color = Some(TEXT3);
    let shown = Plot::new("day chart")
        .id(egui::Id::new(("day chart", num(d, "start") as i64))) // a day of its own; the test reads its range by it
        .height(CHART_HIGH)
        .show_background(false)
        .allow_drag(false)
        .allow_zoom(false)
        .allow_scroll(false)
        .allow_boxed_zoom(false)
        .allow_double_click_reset(false)
        .show_crosshair(false)
        .grid_color(LINE)
        .default_x_bounds(from, to)
        .default_y_bounds(foot, high * 1.04)
        .reset() // the range follows the day: egui_plot keeps the first draw's range in memory, and the day grows
        .x_grid_spacer(move |_| {
            (0..=24)
                .map(|h| GridMark {
                    value: from + h as f64 * hour_x,
                    step_size: if h % 3 == 0 { 3.0 * hour_x } else { hour_x },
                })
                .collect()
        })
        .y_grid_spacer(move |_| {
            let s = step(tall);
            marks
                .iter()
                .map(|(value, _)| GridMark {
                    value: *value,
                    step_size: s,
                })
                .collect()
        })
        .x_axis_formatter(move |m, _| {
            let h = ((m.value - from) / hour_x).round();
            let on = (m.value - (from + h * hour_x)).abs() < 1e-6;
            if on && (h as usize).is_multiple_of(3) && h < 24.0 {
                hour(h as usize)
            } else {
                String::new()
            }
        })
        .custom_y_axes(vec![AxisHints::new_y()
            .min_thickness(36.0)
            .label_spacing(0.0..=Y_LABEL_FULL) // a tall day's 10 % steps sit about 21 pt apart: the labels stay
            .formatter(move |m, _| {
                labels
                    .iter()
                    .find(|(value, _)| (m.value - value).abs() < 1e-9)
                    .map(|(_, label)| label.clone())
                    .unwrap_or_default()
            })])
        .show(ui, |p| {
            let line = |pts: Vec<[f64; 2]>| Line::new("", PlotPoints::from(pts)).allow_hover(false);
            // the bands, all use first: PR Watch's and the builds' over it, a thin line of the card's colour on each
            for (key, colour) in [("all", SESSIONS), ("prwatch", PRWATCH), ("builds", BUILDS)] {
                let band = points(&d["who"]["bands"][key]);
                area::under(p, &band, floor, colour, 0.85);
                for run in runs(&band, floor, high) {
                    p.line(line(run).color(SURFACE).width(1.0));
                }
            }
            hours(p, d, from, hour_x, foot, strip);
            // on a ring of the card's colour, so they read over the bands
            for (path, colour, dashed) in [
                (points(&d["calendar"]), TEXT3, false),
                (points(&d["allowed"]), TEXT2, true),
            ] {
                for run in runs(&path, floor, high) {
                    p.line(line(run.clone()).color(SURFACE).width(4.0));
                    let l = line(run).color(colour).width(1.5);
                    p.line(if dashed {
                        l.style(LineStyle::Dashed { length: 6.0 })
                    } else {
                        l
                    });
                }
            }
            limitmarks::day(p, d, high, crate::limits::lit(p.ctx()).as_deref());
            for run in runs(&steps(d), floor, high) {
                p.line(
                    line(run)
                        .color(RED.gamma_multiply(0.8))
                        .width(1.0)
                        .style(LineStyle::Dashed { length: 4.0 }),
                );
            }
            let builds = &d["builds"];
            for piece in list(&builds["line"]) {
                for run in runs(&points(piece), floor, high) {
                    p.line(
                        line(run)
                            .color(BUILDS)
                            .width(1.5)
                            .style(LineStyle::Dashed { length: 6.0 }),
                    );
                }
            }
            for run in runs(&points(&builds["used"]), floor, high) {
                p.line(line(run).color(BUILDS).width(1.5));
            }
            if let Some(dot) = point(&builds["dot"]) {
                p.points(
                    Points::new("", vec![dot])
                        .shape(MarkerShape::Circle)
                        .radius(3.0)
                        .filled(true)
                        .color(BUILDS),
                );
            }
            for run in runs(&points(&d["zig"]), floor, high) {
                p.line(
                    line(run)
                        .color(week.gamma_multiply(0.8))
                        .width(1.5)
                        .style(LineStyle::Dotted { spacing: 5.0 }),
                );
            }
            if let Some(top) = top {
                p.hline(
                    HLine::new("", top)
                        .color(RED.gamma_multiply(0.8))
                        .width(1.0)
                        .style(LineStyle::Dashed { length: 4.0 }),
                );
            }
            for (key, colour) in [("cross", week)] {
                if let Some(at) = point(&d[key]) {
                    p.vline(
                        VLine::new("", at[0])
                            .color(colour.gamma_multiply(0.7))
                            .width(1.0)
                            .style(LineStyle::Dashed { length: 4.0 }),
                    );
                    p.points(
                        Points::new("", vec![at])
                            .shape(MarkerShape::Circle)
                            .radius(5.0)
                            .filled(false)
                            .color(colour),
                    );
                }
            }
            p.line(line(used.clone()).color(week).width(2.0));
            if let Some(now) = used.last().copied() {
                p.points(
                    Points::new("", vec![now])
                        .shape(MarkerShape::Circle)
                        .radius(4.0)
                        .filled(true)
                        .color(week),
                );
                if today {
                    room_bar(p, d, now, week);
                }
            }
            // only inside the chart, as the week chart: the plot's own pointer reads the whole window
            let at = p.response().hover_pos().map(|pos| p.plot_from_screen(pos));
            if let Some(at) = at.filter(|at| (from..=to).contains(&at.x)) {
                p.vline(VLine::new("", at.x).color(TEXT3).width(1.0));
            }
            at
        });
    ui.visuals_mut().override_text_color = None;
    let rect = shown.response.rect;
    crate::parts::record(ui, "DAY CHART", rect, rect);
    if let Some(at) = shown.inner.filter(|at| (from..to).contains(&at.x)) {
        let h = (((at.x - from) / hour_x).floor() as usize).min(23);
        shown
            .response
            .on_hover_ui_at_pointer(|ui| crate::dayview::hover(ui, d, h));
    }
}

/// Each hour by who under the bands: its use stacked as the bands are (the builds at the foot, PR Watch, your
/// sessions on top), the most-used hour the strip's full height
fn hours(p: &mut egui_plot::PlotUi<'_>, d: &Value, from: f64, hour_x: f64, foot: f64, strip: f64) {
    let rows = list(&d["who"]["hours"]);
    let most = rows
        .iter()
        .map(|h| WHO.iter().map(|(_, key, _)| num(h, key)).sum::<f64>())
        .fold(1e-9, f64::max);
    let mut base = vec![foot; rows.len()];
    for (name, key, colour) in WHO {
        let bars = rows
            .iter()
            .enumerate()
            .map(|(n, h)| {
                let tall = num(h, key) / most * strip;
                let bar = Bar::new(from + (n as f64 + 0.5) * hour_x, tall)
                    .width(hour_x * 0.8)
                    .base_offset(base[n])
                    .fill(colour.gamma_multiply(0.85))
                    .stroke(egui::Stroke::NONE);
                base[n] += tall;
                bar
            })
            .collect();
        p.bar_chart(BarChart::new(name, bars).color(colour).allow_hover(false));
    }
}

/// The gate's room on the dot, at true size: what the builds running still spend in the week's tone, the next
/// build's cost on top, green when it fits, red when it waits
fn room_bar(p: &mut egui_plot::PlotUi<'_>, d: &Value, now: [f64; 2], week: egui::Color32) {
    let r = &d["room"];
    if !r.is_object() {
        return;
    }
    let ([x, y], running, cost) = (now, num(r, "running"), num(r, "cost"));
    let fits = r["fits"].as_bool() == Some(true);
    let bar = |a: f64, b: f64| {
        Line::new("", PlotPoints::from(vec![[x, a], [x, b]]))
            .width(8.0)
            .allow_hover(false)
    };
    p.line(bar(y, y + running).color(week.gamma_multiply(0.7)));
    p.line(bar(y + running, y + running + cost).color(if fits { GREEN } else { RED }));
    if let Some(ring) = point(&d["ring"]) {
        p.line(
            Line::new("", PlotPoints::from(vec![[x, y + running + cost], ring]))
                .color(RED)
                .width(1.0)
                .style(LineStyle::Dotted { spacing: 4.0 }),
        );
        p.points(
            Points::new("", vec![ring])
                .shape(MarkerShape::Circle)
                .radius(5.0)
                .filled(false)
                .color(AMBER),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    /// The maintainer, 2026-11-09 11:50: "can't see shit". The Day chart's top stayed at the day's height of its first
    /// draw (2 %) while the day went on to 2.9 %: the plot kept its first range in egui's memory
    #[test]
    fn the_day_chart_grows_with_the_day() {
        let day = |high: f64| serde_json::json!({"from": 0.0, "to": 24.0, "high": high, "start": 1, "base": 0.0});
        let d = Rc::new(RefCell::new(day(1.9)));
        let top = Rc::new(Cell::new(0.0));
        let (seen, shown) = (d.clone(), top.clone());
        let mut h = egui_kittest::Harness::builder()
            .with_size(egui::vec2(600.0, 400.0))
            .with_context_setup(crate::fonts::Fonts::install)
            .build_ui(move |ui| {
                chart(ui, &Usage::default(), &seen.borrow());
                let id = egui::Id::new(("day chart", 1i64));
                if let Some(m) = egui_plot::PlotMemory::load(ui.ctx(), id) {
                    shown.set(m.bounds().max()[1]);
                }
            });
        h.run_ok();
        assert!(top.get() >= 1.9, "the first draw shows the day: top {}", top.get());
        *d.borrow_mut() = day(3.5);
        h.run_ok();
        assert!(top.get() >= 3.5, "the day grew to 3.5 % and the top stayed at {}", top.get());
    }
}
