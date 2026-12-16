use crate::area::Area;
use crate::controls;
use crate::icons::Icon;
use crate::theme::{self, regular, semibold, Palette, BODY, SMALL};
use crate::usage::{legend, swatch, Swatch};
use crate::weekchart::WeekChart;
use crate::whole::Whole;
use egui::{self, Align, Align2, Color32, Layout, Response, RichText, Ui};
use egui_plot::{
    AxisHints, Bar, BarChart, GridMark, HLine, Line, LineStyle, MarkerShape, Plot, PlotPoint,
    PlotPoints, Points, Text, VLine,
};
use num_traits::ToPrimitive;

const CHART_HIGH: f32 = 230.0;
const Y_LABEL_FULL: f32 = 14.0;
const STRIP: f64 = 0.2;
const LIT: f32 = 2.5;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DayHour {
    pub hour: usize,
    pub total: f64,
    pub prwatch: f64,
    pub sessions: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DayTotals {
    pub total: f64,
    pub prwatch: f64,
    pub sessions: f64,
    pub max_total: f64,
    pub max_prwatch: f64,
    pub max_sessions: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DayClip {
    pub x0: f64,
    pub x1: f64,
    pub left_in: bool,
    pub right_in: bool,
    pub used: f64,
}

pub struct DayPlot<'a> {
    pub id: &'a str,
    pub title: &'a str,
    pub prev: Option<&'a str>,
    pub next: Option<&'a str>,
    pub start_hour: usize,
    pub from: f64,
    pub to: f64,
    pub base: f64,
    pub floor: f64,
    pub high: f64,
    pub week_colour: Color32,
    pub used: &'a [[f64; 2]],
    pub prwatch: &'a [[f64; 2]],
    pub calendar: &'a [[f64; 2]],
    pub allowed: &'a [[f64; 2]],
    pub pause: &'a [[f64; 2]],
    pub go_on: &'a [[f64; 2]],
    pub steps: &'a [[f64; 2]],
    pub zig: &'a [[f64; 2]],
    pub hours: &'a [DayHour],
    pub totals: DayTotals,
    pub active_5h: Option<DayClip>,
    pub lit_line: Option<&'a str>,
    pub note: &'a str,
}

pub struct DayOutcome {
    pub response: Response,
    pub hover: Option<PlotPoint>,
    pub prev_clicked: bool,
    pub next_clicked: bool,
    pub back_clicked: bool,
}

pub struct DayChart;

impl DayChart {
    fn step_for(tall: f64) -> f64 {
        match tall {
            h if h > 90.0 => 20.0,
            h if h > 40.0 => 10.0,
            h if h > 16.0 => 5.0,
            h if h > 6.0 => 2.0,
            h if h > 2.0 => 1.0,
            _ => 0.5,
        }
    }

    fn y_marks(floor: f64, high: f64) -> Vec<(f64, String)> {
        let span = (high - floor).max(1.0);
        let step = Self::step_for(span);
        let mut out = Vec::new();
        let first = (floor / step).ceil() * step;
        let mut y = first;
        while y <= high + 1e-6 {
            let label = if (y - y.round()).abs() < 0.05 {
                format!("{:.0} %", y.round())
            } else {
                format!("{y:.1} %")
            };
            out.push((y, label));
            y += step;
        }
        if out.is_empty() {
            out.push((floor, format!("{floor:.0} %")));
        }
        out
    }

    fn line_width(lit: Option<&str>, key: &str) -> f32 {
        if lit == Some(key) {
            LIT
        } else {
            1.2
        }
    }

    fn hour_label(start_hour: usize, offset: usize) -> String {
        format!("{:02}", (start_hour + offset) % 24)
    }

    pub fn show(ui: &mut Ui, plot: &DayPlot<'_>) -> DayOutcome {
        let t = theme::tokens(ui.ctx());
        let mut prev_clicked = false;
        let mut next_clicked = false;
        let mut back_clicked = false;

        let mut back_on_own_row = false;
        ui.horizontal_wrapped(|ui| {
            if let Some(prev) = plot.prev {
                if controls::walk(ui, Icon::Left.image(theme::SPINNER_SMALL), prev, true) {
                    prev_clicked = true;
                }
            }
            ui.label(RichText::new(plot.title).font(semibold(BODY)).color(t.text));
            if let Some(next) = plot.next {
                if controls::walk(ui, Icon::Right.image(theme::SPINNER_SMALL), next, false) {
                    next_clicked = true;
                }
            }
            let link_w = ui.fonts_mut(|f| {
                f.layout_no_wrap("Back to the week".into(), regular(BODY), t.text)
                    .size()
                    .x
            }) + ui.spacing().item_spacing.x;
            if ui.available_width() >= link_w {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.link(RichText::new("Back to the week")).clicked() {
                        back_clicked = true;
                    }
                });
            } else {
                back_on_own_row = true;
            }
        });
        if back_on_own_row {
            ui.horizontal(|ui| {
                if ui.link(RichText::new("Back to the week")).clicked() {
                    back_clicked = true;
                }
            });
        }

        ui.horizontal_wrapped(|ui| {
            let mut marks = vec![
                Swatch::line("Used", plot.week_colour),
                Swatch::band("PR Watch", t.prwatch),
                Swatch::band("Your sessions", t.sessions),
                Swatch::line("Calendar", t.faint),
                Swatch::dashed("The week allows", t.muted),
            ];
            if !plot.pause.is_empty() {
                marks.push(Swatch::dashed("Pause", t.amber));
            }
            if !plot.go_on.is_empty() {
                marks.push(Swatch::dashed("Go on", t.green));
            }
            if plot.active_5h.is_some() {
                marks.push(Swatch::band("Active 5h", t.violet));
            }
            legend(ui, &marks);
        });

        let (from, to) = (plot.from, plot.to.max(plot.from + 0.01));
        let hours_count = plot.hours.len().clamp(1, 24);
        let hour_x = (to - from) / hours_count.to_f64().unwrap_or(24.0);
        let high = plot.high.max(plot.floor + 1.0);
        let floor = plot.floor;
        let tall = high - floor;
        let strip = tall * STRIP;
        let foot = WeekChart::inset_floor(ui, floor - strip - tall * 0.04, high * 1.04, CHART_HIGH);
        let marks = Self::y_marks(floor, high);
        let labels = marks.clone();
        let start_h = plot.start_hour;
        let prev_text = ui.visuals().override_text_color;
        ui.visuals_mut().override_text_color = Some(t.faint);
        let shown = Plot::new(plot.id)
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
                (0..=hours_count)
                    .map(|h| GridMark {
                        value: from + h.to_f64().unwrap_or_default() * hour_x,
                        step_size: if (start_h + h).is_multiple_of(3) {
                            3.0 * hour_x
                        } else {
                            hour_x
                        },
                    })
                    .collect()
            })
            .y_grid_spacer(move |_| {
                let s = Self::step_for(tall);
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
                let off = Whole::count(h);
                if on && off < hours_count && (start_h + off).is_multiple_of(3) {
                    Self::hour_label(start_h, off)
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
                        .find(|(value, _)| (m.value - value).abs() < 1e-6)
                        .map(|(_, label)| label.clone())
                        .unwrap_or_default()
                })])
            .show(ui, |p| {
                if let Some(clip) = plot.active_5h {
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
                if !plot.used.is_empty() {
                    Area::under(p, plot.used, floor, t.sessions, 0.35);
                }
                if !plot.prwatch.is_empty() {
                    Area::under(p, plot.prwatch, floor, t.prwatch, 0.55);
                }
                Self::bars(p, t, plot.hours, from, hour_x, foot, strip);
                for (path, colour, dashed) in [
                    (plot.calendar, t.faint, false),
                    (plot.allowed, t.muted, true),
                ] {
                    if path.len() >= 2 {
                        let l = line(path.to_vec()).color(colour).width(1.5);
                        p.line(if dashed {
                            l.style(LineStyle::Dashed { length: 6.0 })
                        } else {
                            l
                        });
                    }
                }
                if plot.pause.len() >= 2 {
                    p.line(
                        line(plot.pause.to_vec())
                            .color(t.amber)
                            .width(Self::line_width(plot.lit_line, "pause"))
                            .style(LineStyle::Dashed { length: 4.0 }),
                    );
                }
                if plot.go_on.len() >= 2 {
                    p.line(
                        line(plot.go_on.to_vec())
                            .color(t.green)
                            .width(Self::line_width(plot.lit_line, "go_on"))
                            .style(LineStyle::Dashed { length: 4.0 }),
                    );
                }
                if plot.steps.len() >= 2 {
                    p.line(
                        line(plot.steps.to_vec())
                            .color(t.red.gamma_multiply(0.8))
                            .width(Self::line_width(plot.lit_line, "steps"))
                            .style(LineStyle::Dashed { length: 4.0 }),
                    );
                }
                if plot.zig.len() >= 2 {
                    p.line(
                        line(plot.zig.to_vec())
                            .color(plot.week_colour.gamma_multiply(0.8))
                            .width(1.5)
                            .style(LineStyle::Dotted { spacing: 5.0 }),
                    );
                }
                if high >= 100.0 {
                    p.hline(
                        HLine::new("", 100.0)
                            .color(t.red.gamma_multiply(0.8))
                            .width(1.0)
                            .style(LineStyle::Dashed { length: 4.0 }),
                    );
                }
                p.line(line(plot.used.to_vec()).color(plot.week_colour).width(2.0));
                if let Some(last) = plot.used.last().copied() {
                    p.points(
                        Points::new("", vec![last])
                            .shape(MarkerShape::Circle)
                            .radius(4.0)
                            .filled(true)
                            .color(plot.week_colour),
                    );
                }
                if let Some(clip) = plot.active_5h {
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
                            RichText::new(format!("Active 5h · {:.0} %", clip.used.round()))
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
        ui.visuals_mut().override_text_color = prev_text;
        let hover = shown.inner.filter(|at| (from..=to).contains(&at.x));
        if let Some(at) = hover {
            let h =
                Whole::count(((at.x - from) / hour_x).floor()).min(hours_count.saturating_sub(1));
            if let Some(row) = plot.hours.get(h) {
                shown
                    .response
                    .clone()
                    .on_hover_ui_at_pointer(|ui| Self::hover_tip(ui, start_h, row));
            }
        }
        ui.add_space(theme::SMALL_GAP);
        Self::table(ui, plot);
        if !plot.note.is_empty() {
            ui.label(RichText::new(plot.note).color(t.faint));
        }
        DayOutcome {
            response: shown.response,
            hover,
            prev_clicked,
            next_clicked,
            back_clicked,
        }
    }

    fn bars(
        p: &mut egui_plot::PlotUi<'_>,
        t: &Palette,
        rows: &[DayHour],
        from: f64,
        hour_x: f64,
        foot: f64,
        strip: f64,
    ) {
        if rows.is_empty() {
            return;
        }
        let most = rows
            .iter()
            .map(|h| h.prwatch + h.sessions)
            .fold(1e-9, f64::max);
        let mut base = vec![foot; rows.len()];
        for (name, colour, pick) in [
            ("PR Watch", t.prwatch, true),
            ("Your sessions", t.sessions, false),
        ] {
            let bars = rows
                .iter()
                .enumerate()
                .map(|(n, h)| {
                    let val = if pick { h.prwatch } else { h.sessions };
                    let tall = val / most * strip;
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

    fn hover_tip(ui: &mut Ui, start_hour: usize, row: &DayHour) {
        let t = theme::tokens(ui.ctx());
        ui.label(
            RichText::new(format!(
                "{}:00 to {}:00",
                Self::hour_label(start_hour, row.hour),
                Self::hour_label(start_hour, row.hour + 1)
            ))
            .font(semibold(SMALL))
            .color(t.text),
        );
        egui::Grid::new("day chart hour")
            .num_columns(2)
            .spacing([12.0, 2.0])
            .show(ui, |ui| {
                for (name, val, colour) in [
                    ("PR Watch", row.prwatch, t.prwatch),
                    ("Your sessions", row.sessions, t.sessions),
                ] {
                    ui.horizontal(|ui| {
                        swatch(ui, &Swatch::band(name, colour));
                        ui.label(RichText::new(name).font(regular(SMALL)).color(t.muted));
                    });
                    ui.label(
                        RichText::new(format!("{val:.2} %"))
                            .font(semibold(SMALL))
                            .color(t.text),
                    );
                    ui.end_row();
                }
                ui.label(RichText::new("All").font(regular(SMALL)).color(t.muted));
                ui.label(
                    RichText::new(format!("{:.2} %", row.total))
                        .font(semibold(SMALL))
                        .color(t.text),
                );
                ui.end_row();
            });
    }

    fn table(ui: &mut Ui, plot: &DayPlot<'_>) {
        let t = theme::tokens(ui.ctx());
        egui::Grid::new(("day table", plot.id, plot.title))
            .num_columns(3)
            .spacing([18.0, 4.0])
            .show(ui, |ui| {
                for head in ["Caller", "That day", "Hour max"] {
                    ui.label(RichText::new(head).font(semibold(SMALL)).color(t.faint));
                }
                ui.end_row();
                for (name, colour, day_val, max_val) in [
                    (
                        "PR Watch",
                        t.prwatch,
                        plot.totals.prwatch,
                        plot.totals.max_prwatch,
                    ),
                    (
                        "Your sessions",
                        t.sessions,
                        plot.totals.sessions,
                        plot.totals.max_sessions,
                    ),
                ] {
                    ui.horizontal(|ui| {
                        swatch(ui, &Swatch::band(name, colour));
                        ui.label(RichText::new(name).color(t.muted));
                    });
                    ui.label(
                        RichText::new(format!("{day_val:.1} %"))
                            .font(semibold(BODY))
                            .color(t.text),
                    );
                    ui.label(RichText::new(format!("{max_val:.1} %")).color(t.muted));
                    ui.end_row();
                }
                ui.label(RichText::new("All").color(t.muted));
                ui.label(
                    RichText::new(format!("{:.1} %", plot.totals.total))
                        .font(semibold(BODY))
                        .color(t.text),
                );
                ui.label(RichText::new(format!("{:.1} %", plot.totals.max_total)).color(t.muted));
                ui.end_row();
            });
    }
}
