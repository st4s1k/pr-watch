use crate::area::Area;
use crate::controls::Controls;
use crate::dayscale::DayScale;
use crate::fivehour::{DayClip, FiveHour};
use crate::limitmarks::LimitMarks;
use crate::limits::Limits;
use crate::reader::usage::Usage;
use crate::snapshot::Snapshot;
use crate::usage::{legend, swatch, Swatch, UsageCard};
use crate::week::WeekAxis;
use crate::weekchart::WeekChart;
use crate::whole::Whole;
use crate::Board;
use eframe::egui::{self, Align, Align2, Color32, Layout, RichText, Ui};
use egui_plot::{
    AxisHints, Bar, BarChart, GridMark, HLine, Line, LineStyle, MarkerShape, Plot, PlotPoint,
    PlotPoints, Points, Text, VLine,
};
use jiff::Timestamp;
use num_traits::ToPrimitive;
use prw_ui::icons::Icon;
use prw_ui::theme::{self, regular, semibold, Palette, Tone, BODY, SMALL};
use serde_json::Value;

fn who(t: &Palette) -> [(&'static str, &'static str, Color32); 3] {
    [
        ("Builds", "builds", t.builds),
        ("PR Watch", "prwatch", t.prwatch),
        ("Your sessions", "sessions", t.sessions),
    ]
}

const CHART_HIGH: f32 = 230.0;
const Y_LABEL_FULL: f32 = 14.0;
const STRIP: f64 = 0.2;

pub struct DayView;

impl DayView {
    pub fn start(d: &Value) -> i64 {
        Whole::of(Snapshot::num(d, "start"))
    }

    fn start_hour(u: &Usage, d: &Value) -> usize {
        let ms = Self::start(d);
        if ms <= 0 {
            return 7;
        }
        Timestamp::from_millisecond(ms).map_or(7, |t| {
            usize::try_from(t.to_zoned(WeekChart::zone(u)).hour()).unwrap_or(7)
        })
    }

    fn hour(u: &Usage, d: &Value, n: usize) -> String {
        format!("{:02}", (Self::start_hour(u, d) + n) % 24)
    }

    pub fn day(ui: &mut Ui, b: &mut Board, u: &Usage) {
        let tok = theme::tokens(ui.ctx());
        let days = Snapshot::list(&u.chart["days"]).to_vec();
        let at = days
            .iter()
            .position(|d| b.day == Some(Self::start(d)))
            .or_else(|| days.iter().position(|d| d["today"].as_bool() == Some(true)))
            .or(days.len().checked_sub(1));
        let Some(i) = at else {
            ui.label(RichText::new("The day's hours are not read yet.").color(tok.faint));
            ui.horizontal_wrapped(|ui| UsageCard::mode_pick(ui, b, u));
            return;
        };
        let d = &days[i];
        let five = FiveHour::of(u, &WeekChart::zone(u));
        let clip = five.as_ref().and_then(|fh| {
            fh.day_clip(
                Self::start(d),
                Snapshot::num(d, "from"),
                Snapshot::num(d, "to"),
            )
        });
        Self::nav(ui, b, u, &days, i, five.is_some());
        ui.horizontal_wrapped(|ui| {
            let mut marks: Vec<Swatch> = if d["who"].is_object() {
                who(tok)
                    .iter()
                    .map(|(name, _, colour)| Swatch::band(*name, *colour))
                    .collect()
            } else {
                vec![Swatch::line("Used", UsageCard::tone(u).colour(tok))]
            };
            marks.extend([
                Swatch::line("Calendar", tok.faint),
                Swatch::dashed("The week allows", tok.muted),
            ]);
            if clip.is_some() {
                marks.push(Swatch::band("Active 5h", tok.violet));
            }
            if Self::has_week_from_now(d) {
                marks.push(Swatch::dotted(
                    "Week from now",
                    UsageCard::tone(u).colour(tok).gamma_multiply(0.8),
                ));
            }
            let high = Snapshot::num(d, "high");
            if !DayScale::runs(
                &Snapshot::points(&d["extra"]),
                Snapshot::num(d, "floor"),
                high,
            )
            .is_empty()
            {
                marks.push(Swatch::line(WeekChart::extra_name(u), tok.violet));
            }
            if !DayScale::runs(&DayScale::steps(d), Snapshot::num(d, "floor"), high).is_empty() {
                marks.push(Swatch::dashed("Builds stop", tok.red));
            }
            legend(ui, &marks);
        });
        Self::chart_with(ui, u, d, five.as_ref().zip(clip));
        if let Some(words) = Self::calendar_under(u, d) {
            ui.label(RichText::new(words).color(tok.faint));
        }
        if d["today"].as_bool() == Some(true) {
            ui.add_space(4.0);
            Self::pace(ui, u, d);
            Self::room(ui, u, d);
        }
        if let Some(fh) = five.as_ref().filter(|_| clip.is_some()) {
            fh.day_summary(ui);
        }
        ui.add_space(6.0);
        Self::table(ui, d);
    }

    pub fn has_week_from_now(d: &Value) -> bool {
        d["today"].as_bool() == Some(true)
            && !DayScale::runs(
                &Snapshot::points(&d["zig"]),
                Snapshot::num(d, "floor"),
                Snapshot::num(d, "high"),
            )
            .is_empty()
    }

    pub fn calendar_under(u: &Usage, d: &Value) -> Option<String> {
        let until = match &d["calendar_up"] {
            Value::Null => return None,
            Value::String(_) => "all day".to_string(),
            x => format!(
                "until {}",
                WeekChart::when(u, x.as_f64()?).split_once(' ')?.1
            ),
        };
        Some(format!("The calendar is under this day's start {until}."))
    }

    fn back_link(ui: &mut Ui, b: &mut Board) {
        if ui.link(RichText::new("Back to the week")).clicked() {
            b.picks.insert("chart".into(), "Week".into());
            b.day = None;
        }
    }

    fn nav(ui: &mut Ui, b: &mut Board, u: &Usage, days: &[Value], i: usize, has_5h: bool) {
        let t = theme::tokens(ui.ctx());
        ui.horizontal_wrapped(|ui| {
            UsageCard::chart_pick(ui, b, has_5h);
            UsageCard::mode_pick(ui, b, u);
        });
        let mut back_on_own_row = false;
        ui.horizontal_wrapped(|ui| {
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
            let first = Self::hour(u, &days[i], 0);
            ui.label(
                RichText::new(format!(
                    "{}, {first}:00 to {first}:00",
                    WeekChart::day_name(u, &days[i])
                ))
                .font(semibold(BODY))
                .color(t.text),
            );
            if let Some(after) = days.get(i + 1) {
                if Controls::walk(ui, Icon::Right, &short(after), false) {
                    b.day = Some(Self::start(after));
                }
            }
            let link_w = ui.fonts_mut(|f| {
                f.layout_no_wrap("Back to the week".into(), regular(BODY), t.text)
                    .size()
                    .x
            }) + ui.spacing().item_spacing.x;
            if ui.available_width() >= link_w {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    Self::back_link(ui, b);
                });
            } else {
                back_on_own_row = true;
            }
        });
        if back_on_own_row {
            ui.horizontal(|ui| Self::back_link(ui, b));
        }
    }

    fn pace(ui: &mut Ui, u: &Usage, d: &Value) {
        let t = theme::tokens(ui.ctx());
        let end = format!("{}:00", Self::hour(u, d, 0));
        let words = match Snapshot::point(&d["cross"]) {
            Some(_) => "At this week's pace, the week runs out within this day.".to_string(),
            None => format!("At this week's pace, the week lasts past {end}, this day's end."),
        };
        ui.label(RichText::new(words).color(t.faint));
    }

    fn room(ui: &mut Ui, u: &Usage, d: &Value) {
        let tok = theme::tokens(ui.ctx());
        let r = &d["room"];
        if !r.is_object() {
            return;
        }
        let cost = Snapshot::num(r, "cost") + Snapshot::num(r, "running");
        let took = match r["minutes"].as_f64() {
            Some(m) => format!(" and {m:.0}\u{a0}min"),
            None => String::new(),
        };
        let size = format!("about {cost:.1}\u{a0}% of the week{took}");
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            if r["fits"].as_bool() == Some(true) {
                ui.label(RichText::new("The next build fits").color(Tone::Green.colour(tok)));
                ui.label(
                    RichText::new(format!("under the builds' line: {size}.")).color(tok.faint),
                );
                return;
            }
            let at = r["at"]
                .as_f64()
                .and_then(|ms| WeekAxis::x_at(ms, u.series().map_or("", |s| s.start.as_str())));
            ui.label(RichText::new("The next build waits").color(tok.red));
            if let Some(x) = at {
                ui.label(RichText::new("till").color(tok.faint));
                ui.label(
                    RichText::new(WeekChart::when(u, x).replace(' ', "\u{a0}"))
                        .font(semibold(BODY))
                        .color(tok.amber),
                );
            }
            ui.label(
                RichText::new(format!("for room under the builds' line: {size}.")).color(tok.faint),
            );
        });
    }

    fn table(ui: &mut Ui, d: &Value) {
        let t = theme::tokens(ui.ctx());
        if d["who"].is_object() {
            let w = who(t);
            let (total, most) = (&d["who"]["total"], &d["who"]["most"]);
            egui::Grid::new(("day table", Self::start(d)))
                .num_columns(3)
                .spacing([24.0, 4.0])
                .show(ui, |ui| {
                    for head in ["", "That day", "An hour at most"] {
                        ui.label(RichText::new(head).font(semibold(SMALL)).color(t.faint));
                    }
                    ui.end_row();
                    for (name, key, colour) in [w[0], w[2], w[1]] {
                        ui.horizontal(|ui| {
                            swatch(ui, &Swatch::band(name, colour));
                            ui.label(RichText::new(name).color(t.muted));
                        });
                        ui.label(
                            RichText::new(format!("{:.1} %", Snapshot::num(total, key)))
                                .font(semibold(BODY))
                                .color(t.text),
                        );
                        ui.label(
                            RichText::new(format!("{:.1} %", Snapshot::num(most, key)))
                                .color(t.muted),
                        );
                        ui.end_row();
                    }
                    ui.label(RichText::new("All").color(t.muted));
                    ui.label(
                        RichText::new(format!("{:.1} %", Snapshot::num(total, "all")))
                            .font(semibold(BODY))
                            .color(t.text),
                    );
                    ui.label(
                        RichText::new(format!("{:.1} %", Snapshot::num(most, "all")))
                            .color(t.muted),
                    );
                    ui.end_row();
                    if let Some(back) = d["who"]["gave_back"].as_f64() {
                        ui.label(RichText::new("Resets gave back").color(t.faint));
                        ui.label(RichText::new(format!("≈ {back:.0} %")).color(t.muted));
                        ui.end_row();
                    }
                });
        }
        let (from, to) = (Snapshot::num(d, "from"), Snapshot::num(d, "to"));
        let allowed = Snapshot::point(&d["allowed"][1]).map_or(0.0, |p| p[1]);
        let days = ((100.0 - from) / (to - from).max(1e-9)).round();
        let left = 100.0 - Snapshot::num(d, "base");
        ui.label(
            RichText::new(format!(
                "The week allowed {allowed:.1}\u{a0}% that day: {left:.1}\u{a0}% left over {days:.0} days."
            ))
            .color(t.faint),
        );
    }

    pub fn hover(ui: &mut Ui, u: &Usage, d: &Value, h: usize) {
        let t = theme::tokens(ui.ctx());
        let row = &Snapshot::list(&d["who"]["hours"])
            .get(h)
            .cloned()
            .unwrap_or(Value::Null);
        ui.label(
            RichText::new(format!(
                "{}:00 to {}:00",
                Self::hour(u, d, h),
                Self::hour(u, d, h + 1)
            ))
            .font(semibold(SMALL))
            .color(t.text),
        );
        egui::Grid::new("day hour")
            .num_columns(2)
            .spacing([12.0, 2.0])
            .show(ui, |ui| {
                for (name, key, colour) in who(t) {
                    ui.horizontal(|ui| {
                        swatch(ui, &Swatch::band(name, colour));
                        ui.label(RichText::new(name).font(regular(SMALL)).color(t.muted));
                    });
                    ui.label(
                        RichText::new(format!("{:.2} %", Snapshot::num(row, key)))
                            .font(semibold(SMALL))
                            .color(t.text),
                    );
                    ui.end_row();
                }
                ui.label(RichText::new("All").font(regular(SMALL)).color(t.muted));
                ui.label(
                    RichText::new(format!("{:.2} %", Snapshot::num(row, "all")))
                        .font(semibold(SMALL))
                        .color(t.text),
                );
                ui.end_row();
            });
    }

    #[cfg(test)]
    fn chart(ui: &mut Ui, u: &Usage, d: &Value) {
        let five = FiveHour::of(u, &WeekChart::zone(u));
        let clip = five.as_ref().and_then(|fh| {
            fh.day_clip(
                Self::start(d),
                Snapshot::num(d, "from"),
                Snapshot::num(d, "to"),
            )
        });
        Self::chart_with(ui, u, d, five.as_ref().zip(clip));
    }

    fn chart_with(ui: &mut Ui, u: &Usage, d: &Value, active_5h: Option<(&FiveHour, DayClip)>) {
        let t = theme::tokens(ui.ctx());
        let (from, to) = (Snapshot::num(d, "from"), Snapshot::num(d, "to"));
        let high = Snapshot::num(d, "high").max(1.0);
        let hour_x = (to - from) / 24.0;
        let base = Snapshot::num(d, "base");
        let top = DayScale::hundred(base, high);
        let floor = Snapshot::num(d, "floor");
        let marks = DayScale::y_marks(base, floor, high);
        let labels = marks.clone();
        let tall = high - floor;
        let strip = tall * STRIP;
        let foot = floor - (strip + tall * 0.04);
        let week = UsageCard::tone(u).colour(t);
        let used = Snapshot::points(&d["used"]);
        let today = d["today"].as_bool() == Some(true);
        let start_h = Self::start_hour(u, d);
        ui.visuals_mut().override_text_color = Some(t.faint);
        let shown = Plot::new("day chart")
            .id(egui::Id::unique(("day chart", Self::start(d))))
            .width(ui.available_width().max(1.0))
            .height(CHART_HIGH)
            .show_background(false)
            .allow_drag(false)
            .allow_zoom(false)
            .allow_scroll(false)
            .allow_boxed_zoom(false)
            .allow_double_click_reset(false)
            .show_crosshair(false)
            .grid_color(t.edge)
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
                    format!("{:02}", (start_h + Whole::count(h)) % 24)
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
                if let Some((_, clip)) = active_5h {
                    Area::between(
                        p,
                        &[[clip.x0, foot], [clip.x1, foot]],
                        &[[clip.x0, high * 1.04], [clip.x1, high * 1.04]],
                        t.violet,
                        0.12,
                    );
                }
                let line =
                    |pts: Vec<[f64; 2]>| Line::new("", PlotPoints::from(pts)).allow_hover(false);
                if d["who"].is_object() {
                    for (key, colour) in [
                        ("all", t.sessions),
                        ("prwatch", t.prwatch),
                        ("builds", t.builds),
                    ] {
                        let band = Snapshot::points(&d["who"]["bands"][key]);
                        Area::under(p, &band, floor, colour, 0.85);
                        for run in DayScale::runs(&band, floor, high) {
                            p.line(line(run).color(t.bg).width(1.0));
                        }
                    }
                    Self::hours(p, t, d, from, hour_x, foot, strip);
                }
                for (path, colour, dashed) in [
                    (Snapshot::points(&d["calendar"]), t.faint, false),
                    (Snapshot::points(&d["allowed"]), t.muted, true),
                ] {
                    for run in DayScale::runs(&path, floor, high) {
                        p.line(line(run.clone()).color(t.bg).width(4.0));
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
                            .color(t.red.gamma_multiply(0.8))
                            .width(1.0)
                            .style(LineStyle::Dashed { length: 4.0 }),
                    );
                }
                for run in DayScale::runs(&Snapshot::points(&d["zig"]), floor, high) {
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
                            .color(t.red.gamma_multiply(0.8))
                            .width(1.0)
                            .style(LineStyle::Dashed { length: 4.0 }),
                    );
                }
                {
                    let (key, colour) = ("cross", week);
                    if let Some(at) = Snapshot::point(&d[key]) {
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
                for run in DayScale::runs(&Snapshot::points(&d["extra"]), floor, high) {
                    p.line(line(run).color(t.violet).width(2.0));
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
                        Self::room_bar(p, t, d, now, week);
                    }
                }
                if let Some((fh, clip)) = active_5h {
                    let border = |x: f64| {
                        VLine::new("", x)
                            .color(t.violet.gamma_multiply(0.75))
                            .width(1.0)
                            .style(LineStyle::Dashed { length: 4.0 })
                    };
                    if clip.left_in {
                        p.vline(border(clip.x0));
                    }
                    if clip.right_in {
                        p.vline(border(clip.x1));
                    }
                    p.text(
                        Text::new(
                            "",
                            PlotPoint::new(clip.x0.midpoint(clip.x1), high * 1.01),
                            RichText::new(format!("Active 5h \u{b7} {:.0} %", fh.used.round()))
                                .font(semibold(SMALL))
                                .color(t.violet),
                        )
                        .anchor(Align2::CENTER_TOP)
                        .allow_hover(false),
                    );
                }
                let at = p.response().hover_pos().map(|pos| p.plot_from_screen(pos));
                if let Some(at) = at.filter(|at| (from..=to).contains(&at.x)) {
                    p.vline(VLine::new("", at.x).color(t.faint).width(1.0));
                }
                at
            });
        ui.visuals_mut().override_text_color = None;
        let rect = shown.response.rect;
        crate::parts::record(ui, "DAY CHART", rect, rect);
        if d["who"].is_object() {
            if let Some(at) = shown.inner.filter(|at| (from..to).contains(&at.x)) {
                let h = Whole::count(((at.x - from) / hour_x).floor()).min(23);
                shown
                    .response
                    .on_hover_ui_at_pointer(|ui| Self::hover(ui, u, d, h));
            }
        }
    }

    fn hours(
        p: &mut egui_plot::PlotUi<'_>,
        t: &Palette,
        d: &Value,
        from: f64,
        hour_x: f64,
        foot: f64,
        strip: f64,
    ) {
        let rows = Snapshot::list(&d["who"]["hours"]);
        let w = who(t);
        let most = rows
            .iter()
            .map(|h| {
                w.iter()
                    .map(|(_, key, _)| Snapshot::num(h, key))
                    .sum::<f64>()
            })
            .fold(1e-9, f64::max);
        let mut base = vec![foot; rows.len()];
        for (name, key, colour) in w {
            let bars = rows
                .iter()
                .enumerate()
                .map(|(n, h)| {
                    let tall = Snapshot::num(h, key) / most * strip;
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

    fn room_bar(
        plot: &mut egui_plot::PlotUi<'_>,
        t: &Palette,
        day: &Value,
        now: [f64; 2],
        week: egui::Color32,
    ) {
        let room = &day["room"];
        if !room.is_object() {
            return;
        }
        let ([x, y], running, cost) = (
            now,
            Snapshot::num(room, "running"),
            Snapshot::num(room, "cost"),
        );
        let fits = room["fits"].as_bool() == Some(true);
        let bar = |a: f64, b: f64| {
            Line::new("", PlotPoints::from(vec![[x, a], [x, b]]))
                .width(8.0)
                .allow_hover(false)
        };
        plot.line(bar(y, y + running).color(week.gamma_multiply(0.7)));
        plot.line(bar(y + running, y + running + cost).color(if fits { t.green } else { t.red }));
        if let Some(ring) = Snapshot::point(&day["ring"]) {
            plot.line(
                Line::new("", PlotPoints::from(vec![[x, y + running + cost], ring]))
                    .color(t.red)
                    .width(1.0)
                    .style(LineStyle::Dotted { spacing: 4.0 }),
            );
            plot.points(
                Points::new("", vec![ring])
                    .shape(MarkerShape::Circle)
                    .radius(5.0)
                    .filled(false)
                    .color(t.amber),
            );
        }
    }
}

#[cfg(test)]
#[path = "tests/dayview.rs"]
mod tests;
