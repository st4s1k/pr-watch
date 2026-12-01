use crate::area::Area;
use crate::controls::Controls;
use crate::dayscale::DayScale;
use crate::icons::Icon;
use crate::limitmarks::LimitMarks;
use crate::limits::Limits;
use crate::read::{list, num, point, points};
use crate::reader::usage::Usage;
use crate::theme::{
    regular, semibold, Tone, AMBER, BUILDS, GREEN, LINE, PRWATCH, RED, SESSIONS, SMALL, SURFACE,
    TEXT, TEXT2, TEXT3, VIOLET,
};
use crate::usage::{legend, swatch, Swatch, UsageCard};
use crate::week::WeekAxis;
use crate::weekchart::WeekChart;
use crate::whole::Whole;
use crate::Board;
use eframe::egui::{self, Align, Layout, RichText, Ui};
use egui_plot::{
    AxisHints, Bar, BarChart, GridMark, HLine, Line, LineStyle, MarkerShape, Plot, PlotPoints,
    Points, VLine,
};
use num_traits::ToPrimitive;
use serde_json::Value;

pub const WHO: [(&str, &str, egui::Color32); 3] = [
    ("Builds", "builds", BUILDS),
    ("PR Watch", "prwatch", PRWATCH),
    ("Your sessions", "sessions", SESSIONS),
];

const CHART_HIGH: f32 = 230.0;
const Y_LABEL_FULL: f32 = 14.0;
const STRIP: f64 = 0.2;

pub struct DayView;

impl DayView {
    pub fn start(d: &Value) -> i64 {
        Whole::of(num(d, "start"))
    }

    pub fn day(ui: &mut Ui, b: &mut Board, u: &Usage) {
        let days = list(&u.chart["days"]).to_vec();
        let at = days
            .iter()
            .position(|d| b.day == Some(Self::start(d)))
            .or_else(|| days.iter().position(|d| d["today"].as_bool() == Some(true)))
            .or(days.len().checked_sub(1));
        let Some(i) = at else {
            ui.label(RichText::new("The day's hours are not read yet.").color(TEXT3));
            return;
        };
        let d = &days[i];
        Self::nav(ui, b, u, &days, i);
        ui.horizontal_wrapped(|ui| {
            let mut marks: Vec<Swatch> = WHO
                .iter()
                .map(|(name, _, colour)| Swatch::band(*name, *colour))
                .collect();
            marks.extend([
                Swatch::line("Calendar", TEXT3),
                Swatch::dashed("The week allows", TEXT2),
            ]);
            if Self::has_week_from_now(d) {
                marks.push(Swatch::dotted(
                    "Week from now",
                    UsageCard::tone(u).colour().gamma_multiply(0.8),
                ));
            }
            let high = num(d, "high");
            if !DayScale::runs(&points(&d["extra"]), num(d, "floor"), high).is_empty() {
                marks.push(Swatch::line(WeekChart::extra_name(u), VIOLET));
            }
            if list(&d["builds"]["line"])
                .iter()
                .any(|piece| !DayScale::runs(&points(piece), num(d, "floor"), high).is_empty())
            {
                marks.push(Swatch::dashed("Builds' line", BUILDS));
            }
            if !DayScale::runs(&DayScale::steps(d), num(d, "floor"), high).is_empty() {
                marks.push(Swatch::dashed("Builds stop", RED));
            }
            legend(ui, &marks);
        });
        Self::chart(ui, u, d);
        if let Some(words) = Self::calendar_under(d) {
            ui.label(RichText::new(words).color(TEXT3));
        }
        if d["today"].as_bool() == Some(true) {
            ui.add_space(4.0);
            Self::pace(ui, d);
            Self::room(ui, u, d);
        }
        ui.add_space(6.0);
        Self::table(ui, d);
    }

    pub fn has_week_from_now(d: &Value) -> bool {
        d["today"].as_bool() == Some(true)
            && !DayScale::runs(&points(&d["zig"]), num(d, "floor"), num(d, "high")).is_empty()
    }

    pub fn calendar_under(d: &Value) -> Option<String> {
        let until = match &d["calendar_up"] {
            Value::Null => return None,
            Value::String(_) => "all day".to_string(),
            x => format!("until {}", WeekAxis::when(x.as_f64()?).split_once(' ')?.1),
        };
        Some(format!("The calendar is under this day's start {until}."))
    }

    fn nav(ui: &mut Ui, b: &mut Board, u: &Usage, days: &[Value], i: usize) {
        ui.horizontal(|ui| {
            UsageCard::chart_pick(ui, b);
            let short = |d: &Value| {
                WeekChart::day_name(u, d)
                    .chars()
                    .take(3)
                    .collect::<String>()
            };
            if let Some(before) = i.checked_sub(1).map(|j| &days[j]) {
                if Controls::walk(ui, Icon::Left, &short(before), true) {
                    b.day = Some(Self::start(before));
                }
            }
            let first = WeekAxis::hour(0);
            ui.label(
                RichText::new(format!(
                    "{}, {first}:00 to {first}:00",
                    WeekChart::day_name(u, &days[i])
                ))
                .font(semibold(crate::theme::BODY))
                .color(TEXT),
            );
            if let Some(after) = days.get(i + 1) {
                if Controls::walk(ui, Icon::Right, &short(after), false) {
                    b.day = Some(Self::start(after));
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.link(RichText::new("Back to the week")).clicked() {
                    b.picks.insert("chart".into(), "Week".into());
                    b.day = None;
                }
            });
        });
    }

    fn pace(ui: &mut Ui, d: &Value) {
        let end = format!("{}:00", WeekAxis::hour(0));
        let words = match point(&d["cross"]) {
            Some(_) => "At this week's pace, the week runs out within this day.".to_string(),
            None => format!("At this week's pace, the week lasts past {end}, this day's end."),
        };
        ui.label(RichText::new(words).color(TEXT3));
    }

    fn room(ui: &mut Ui, u: &Usage, d: &Value) {
        let r = &d["room"];
        if !r.is_object() {
            return;
        }
        let cost = num(r, "cost") + num(r, "running");
        let took = match r["minutes"].as_f64() {
            Some(m) => format!(" and {m:.0}\u{a0}min"),
            None => String::new(),
        };
        let size = format!("about {cost:.1}\u{a0}% of the week{took}");
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            if r["fits"].as_bool() == Some(true) {
                ui.label(RichText::new("The next build fits").color(Tone::Good.colour()));
                ui.label(RichText::new(format!("under the builds' line: {size}.")).color(TEXT3));
                return;
            }
            let at = r["at"]
                .as_f64()
                .and_then(|ms| WeekAxis::x_at(ms, u.series().map_or("", |s| s.start.as_str())));
            ui.label(RichText::new("The next build waits").color(RED));
            if let Some(x) = at {
                ui.label(RichText::new("till").color(TEXT3));
                ui.label(
                    RichText::new(WeekAxis::when(x).replace(' ', "\u{a0}"))
                        .font(semibold(crate::theme::BODY))
                        .color(AMBER),
                );
            }
            ui.label(
                RichText::new(format!("for room under the builds' line: {size}.")).color(TEXT3),
            );
        });
    }

    fn table(ui: &mut Ui, d: &Value) {
        let (total, most) = (&d["who"]["total"], &d["who"]["most"]);
        egui::Grid::new(("day table", Self::start(d)))
            .num_columns(3)
            .spacing([24.0, 4.0])
            .show(ui, |ui| {
                for head in ["", "That day", "An hour at most"] {
                    ui.label(RichText::new(head).font(semibold(SMALL)).color(TEXT3));
                }
                ui.end_row();
                for (name, key, colour) in [WHO[0], WHO[2], WHO[1]] {
                    ui.horizontal(|ui| {
                        swatch(ui, &Swatch::band(name, colour));
                        ui.label(RichText::new(name).color(TEXT2));
                    });
                    ui.label(
                        RichText::new(format!("{:.1} %", num(total, key)))
                            .font(semibold(crate::theme::BODY))
                            .color(TEXT),
                    );
                    ui.label(RichText::new(format!("{:.1} %", num(most, key))).color(TEXT2));
                    ui.end_row();
                }
                ui.label(RichText::new("All").color(TEXT2));
                ui.label(
                    RichText::new(format!("{:.1} %", num(total, "all")))
                        .font(semibold(crate::theme::BODY))
                        .color(TEXT),
                );
                ui.label(RichText::new(format!("{:.1} %", num(most, "all"))).color(TEXT2));
                ui.end_row();
                if let Some(back) = d["who"]["gave_back"].as_f64() {
                    ui.label(RichText::new("Resets gave back").color(TEXT3));
                    ui.label(RichText::new(format!("≈ {back:.0} %")).color(TEXT2));
                    ui.end_row();
                }
            });
        let (from, to) = (num(d, "from"), num(d, "to"));
        let allowed = point(&d["allowed"][1]).map(|p| p[1]).unwrap_or(0.0);
        let days = ((100.0 - from) / (to - from).max(1e-9)).round();
        let left = 100.0 - num(d, "base");
        ui.label(
            RichText::new(format!(
                "The week allowed {allowed:.1}\u{a0}% that day: {left:.1}\u{a0}% left over {days:.0} days."
            ))
            .color(TEXT3),
        );
        if let Some((spent, own)) = Self::builds_against_line(d) {
            let (words, colour) = if spent <= own {
                ("stayed under", GREEN)
            } else {
                ("went over", AMBER)
            };
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                ui.label(RichText::new("Builds").color(TEXT3));
                ui.label(RichText::new(words).color(colour));
                ui.label(
                    RichText::new(format!("their line: {spent:.1}\u{a0}% of {own:.1}\u{a0}%."))
                        .color(TEXT3),
                );
            });
        }
    }

    fn builds_against_line(d: &Value) -> Option<(f64, f64)> {
        let builds = &d["builds"];
        let rises = |path: &[[f64; 2]]| {
            path.windows(2)
                .map(|w| (w[1][1] - w[0][1]).max(0.0))
                .sum::<f64>()
        };
        let pieces = list(&builds["line"]);
        let spent = d["who"]["total"]["builds"].as_f64()?;
        (!pieces.is_empty()).then(|| {
            (
                spent,
                pieces.iter().map(|piece| rises(&points(piece))).sum(),
            )
        })
    }

    pub fn hover(ui: &mut Ui, d: &Value, h: usize) {
        let row = &list(&d["who"]["hours"])
            .get(h)
            .cloned()
            .unwrap_or(Value::Null);
        ui.label(
            RichText::new(format!(
                "{}:00 to {}:00",
                WeekAxis::hour(h),
                WeekAxis::hour(h + 1)
            ))
            .font(semibold(SMALL))
            .color(TEXT),
        );
        egui::Grid::new("day hour")
            .num_columns(2)
            .spacing([12.0, 2.0])
            .show(ui, |ui| {
                for (name, key, colour) in WHO {
                    ui.horizontal(|ui| {
                        swatch(ui, &Swatch::band(name, colour));
                        ui.label(RichText::new(name).font(regular(SMALL)).color(TEXT2));
                    });
                    ui.label(
                        RichText::new(format!("{:.2} %", num(row, key)))
                            .font(semibold(SMALL))
                            .color(TEXT),
                    );
                    ui.end_row();
                }
                ui.label(RichText::new("All").font(regular(SMALL)).color(TEXT2));
                ui.label(
                    RichText::new(format!("{:.2} %", num(row, "all")))
                        .font(semibold(SMALL))
                        .color(TEXT),
                );
                ui.end_row();
            });
    }

    fn chart(ui: &mut Ui, u: &Usage, d: &Value) {
        let (from, to) = (num(d, "from"), num(d, "to"));
        let high = num(d, "high").max(1.0);
        let hour_x = (to - from) / 24.0;
        let base = num(d, "base");
        let top = DayScale::hundred(base, high);
        let floor = num(d, "floor");
        let marks = DayScale::y_marks(base, floor, high);
        let labels = marks.clone();
        let tall = high - floor;
        let strip = tall * STRIP;
        let foot = floor - (strip + tall * 0.04);
        let week = UsageCard::tone(u).colour();
        let used = points(&d["used"]);
        let today = d["today"].as_bool() == Some(true);
        ui.visuals_mut().override_text_color = Some(TEXT3);
        let shown = Plot::new("day chart")
            .id(egui::Id::unique(("day chart", Self::start(d))))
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
            .reset()
            .x_grid_spacer(move |_| {
                (0..=24)
                    .map(|h| GridMark {
                        value: from + f64::from(h) * hour_x,
                        step_size: if h % 3 == 0 { 3.0 * hour_x } else { hour_x },
                    })
                    .collect()
            })
            .y_grid_spacer(move |_| {
                let s = DayScale::step(tall);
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
                if on && Whole::count(h).is_multiple_of(3) && h < 24.0 {
                    WeekAxis::hour(Whole::count(h))
                } else {
                    String::new()
                }
            })
            .custom_y_axes(vec![AxisHints::new_y()
                .min_thickness(36.0)
                .label_spacing(0.0..=Y_LABEL_FULL)
                .formatter(move |m, _| {
                    labels
                        .iter()
                        .find(|(value, _)| (m.value - value).abs() < 1e-9)
                        .map(|(_, label)| label.clone())
                        .unwrap_or_default()
                })])
            .show(ui, |p| {
                let line =
                    |pts: Vec<[f64; 2]>| Line::new("", PlotPoints::from(pts)).allow_hover(false);
                for (key, colour) in [("all", SESSIONS), ("prwatch", PRWATCH), ("builds", BUILDS)] {
                    let band = points(&d["who"]["bands"][key]);
                    Area::under(p, &band, floor, colour, 0.85);
                    for run in DayScale::runs(&band, floor, high) {
                        p.line(line(run).color(SURFACE).width(1.0));
                    }
                }
                Self::hours(p, d, from, hour_x, foot, strip);
                for (path, colour, dashed) in [
                    (points(&d["calendar"]), TEXT3, false),
                    (points(&d["allowed"]), TEXT2, true),
                ] {
                    for run in DayScale::runs(&path, floor, high) {
                        p.line(line(run.clone()).color(SURFACE).width(4.0));
                        let l = line(run).color(colour).width(1.5);
                        p.line(if dashed {
                            l.style(LineStyle::Dashed { length: 6.0 })
                        } else {
                            l
                        });
                    }
                }
                LimitMarks::day(p, d, high, Limits::lit(p.ctx()).as_deref());
                for run in DayScale::runs(&DayScale::steps(d), floor, high) {
                    p.line(
                        line(run)
                            .color(RED.gamma_multiply(0.8))
                            .width(1.0)
                            .style(LineStyle::Dashed { length: 4.0 }),
                    );
                }
                let builds = &d["builds"];
                for piece in list(&builds["line"]) {
                    for run in DayScale::runs(&points(piece), floor, high) {
                        p.line(
                            line(run)
                                .color(BUILDS)
                                .width(1.5)
                                .style(LineStyle::Dashed { length: 6.0 }),
                        );
                    }
                }
                for run in DayScale::runs(&points(&builds["used"]), floor, high) {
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
                for run in DayScale::runs(&points(&d["zig"]), floor, high) {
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
                {
                    let (key, colour) = ("cross", week);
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
                for run in DayScale::runs(&points(&d["extra"]), floor, high) {
                    p.line(line(run).color(VIOLET).width(2.0));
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
                        Self::room_bar(p, d, now, week);
                    }
                }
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
            let h = Whole::count(((at.x - from) / hour_x).floor()).min(23);
            shown
                .response
                .on_hover_ui_at_pointer(|ui| Self::hover(ui, d, h));
        }
    }

    fn hours(
        p: &mut egui_plot::PlotUi<'_>,
        d: &Value,
        from: f64,
        hour_x: f64,
        foot: f64,
        strip: f64,
    ) {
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
                    let bar =
                        Bar::new(from + (n.to_f64().unwrap_or_default() + 0.5) * hour_x, tall)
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
}

#[cfg(test)]
#[path = "tests/dayview.rs"]
mod tests;
