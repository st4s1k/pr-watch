use crate::area::Area;
use crate::controls;
pub use crate::dayplot::{DayClip, DayHour, DayOutcome, DayPlot, DayRoom, DayTotals};
use crate::dayscale::DayScale;
use crate::icons::Icon;
use crate::theme::{self, regular, semibold, Palette, BODY, SMALL};
use crate::usage::{legend, swatch, Swatch};
use crate::weekchart::WeekChart;
use crate::whole::Whole;
use egui::{self, Align, Color32, Layout, Pos2, Rect, RichText, Stroke, Ui};
use egui_plot::{
    AxisHints, Bar, BarChart, GridMark, HLine, Line, LineStyle, MarkerShape, Plot, PlotPoint,
    PlotPoints, PlotTransform, PlotUi, Points, VLine,
};
use num_traits::ToPrimitive;

const CHART_HIGH: f32 = 230.0;
const Y_LABEL_FULL: f32 = 14.0;
const STRIP: f64 = 0.2;
const LIT: f32 = 2.5;

struct DayGeom {
    from: f64,
    to: f64,
    hours_count: usize,
    hour_x: f64,
    floor: f64,
    high: f64,
    tall: f64,
    strip: f64,
    strip_top: f64,
    foot: f64,
    has_builds: bool,
}

struct NavClicks {
    prev: bool,
    next: bool,
    back: bool,
}

pub struct DayChart;

impl DayChart {
    fn line_width(lit: Option<&str>, key: &str) -> f32 {
        if lit == Some(key) {
            LIT
        } else {
            1.0
        }
    }

    fn geometry(ui: &Ui, plot: &DayPlot<'_>) -> DayGeom {
        let (from, to) = (plot.from, plot.to.max(plot.from + 0.01));
        let hours_count = if plot.hours.is_empty() {
            24
        } else {
            plot.hours.len().clamp(1, 24)
        };
        let hour_x = (to - from) / plot.span_hours(hours_count);
        let floor = plot.floor;
        let high = plot
            .high
            .max(floor + 1.0)
            .max(
                plot.calendar
                    .iter()
                    .map(|p| p[1])
                    .fold(f64::NEG_INFINITY, f64::max),
            )
            .max(
                plot.allowed
                    .iter()
                    .map(|p| p[1])
                    .fold(f64::NEG_INFINITY, f64::max),
            )
            .max(
                plot.five_h_ladder
                    .iter()
                    .map(|p| p[1])
                    .fold(f64::NEG_INFINITY, f64::max),
            );
        let tall = high - floor;
        let strip = tall * STRIP;
        let strip_top = floor - tall * 0.09;
        let foot = WeekChart::inset_floor(ui, strip_top - strip, high * 1.04, CHART_HIGH);
        DayGeom {
            from,
            to,
            hours_count,
            hour_x,
            floor,
            high,
            tall,
            strip,
            strip_top,
            foot,
            has_builds: !plot.builds.is_empty(),
        }
    }

    fn nav(ui: &mut Ui, t: &Palette, plot: &DayPlot<'_>) -> NavClicks {
        let mut clicks = NavClicks {
            prev: false,
            next: false,
            back: false,
        };
        let heading = plot.heading();
        let mut back_on_own_row = false;
        ui.horizontal_wrapped(|ui| {
            if let Some(prev) = plot.prev {
                if controls::walk(ui, Icon::Left.image(theme::SPINNER_SMALL), prev, true) {
                    clicks.prev = true;
                }
            }
            ui.label(RichText::new(&heading).font(semibold(BODY)).color(t.text));
            if let Some(next) = plot.next {
                if controls::walk(ui, Icon::Right.image(theme::SPINNER_SMALL), next, false) {
                    clicks.next = true;
                }
            }
            let link_w = ui.fonts_mut(|f| {
                f.layout_no_wrap("Back to the week".into(), regular(BODY), t.text)
                    .size()
                    .x
            }) + ui.spacing().item_spacing.x;
            if ui.available_size_before_wrap().x >= link_w {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.link(RichText::new("Back to the week")).clicked() {
                        clicks.back = true;
                    }
                });
            } else {
                back_on_own_row = true;
            }
        });
        if back_on_own_row {
            ui.horizontal(|ui| {
                if ui.link(RichText::new("Back to the week")).clicked() {
                    clicks.back = true;
                }
            });
        }
        clicks
    }

    fn legend_row(
        ui: &mut Ui,
        t: &Palette,
        plot: &DayPlot<'_>,
        g: &DayGeom,
        zig_runs: &[Vec<[f64; 2]>],
        extra_runs: &[Vec<[f64; 2]>],
        step_runs: &[Vec<[f64; 2]>],
    ) {
        ui.horizontal_wrapped(|ui| {
            let mut marks = if g.has_builds {
                vec![
                    Swatch::band("Builds", t.builds),
                    Swatch::band("PR Watch", t.prwatch),
                    Swatch::band("Your sessions", t.sessions),
                ]
            } else if !plot.prwatch.is_empty() {
                vec![
                    Swatch::line("Used", plot.week_colour),
                    Swatch::band("PR Watch", t.prwatch),
                    Swatch::band("Your sessions", t.sessions),
                ]
            } else {
                vec![Swatch::line("Used", plot.week_colour)]
            };
            marks.extend([
                Swatch::line("Calendar", t.faint),
                Swatch::dashed("The week allows", t.muted),
            ]);
            if plot.show_gate_legend {
                if !plot.pause.is_empty() {
                    marks.push(Swatch::dashed("Pause", t.violet));
                }
                if !plot.go_on.is_empty() {
                    marks.push(Swatch::dashed("Go on", t.green));
                }
            }
            if plot.active_5h.is_some() {
                marks.push(Swatch::band("Active 5h", t.violet));
            }
            if !DayScale::runs(plot.five_h_ladder, g.floor, g.high).is_empty() {
                marks.push(Swatch::line("5h limit", t.violet));
            }
            if !zig_runs.is_empty() {
                marks.push(Swatch::dotted(
                    "Week from now",
                    plot.week_colour.gamma_multiply(0.8),
                ));
            }
            if let Some(name) = plot.extra_label.filter(|_| !extra_runs.is_empty()) {
                marks.push(Swatch::line(name, t.violet));
            }
            if !step_runs.is_empty() {
                marks.push(Swatch::dashed("Builds stop", t.red));
            }
            legend(ui, &marks);
        });
    }

    fn x_ticks(plot: &DayPlot<'_>, g: &DayGeom) -> Vec<(f64, usize)> {
        let start_h = plot.start_hour % 24;
        let start_m = plot.start_min % 60;
        let first_off = if start_m == 0 {
            0.0
        } else {
            (60 - start_m).to_f64().unwrap_or_default() / 60.0
        };
        let first_h = if start_m == 0 {
            start_h
        } else {
            (start_h + 1) % 24
        };
        let mut out = Vec::new();
        for k in 0..=25usize {
            let x = g.from + (first_off + k.to_f64().unwrap_or_default()) * g.hour_x;
            if x > g.to + 1e-6 {
                break;
            }
            out.push((x, (first_h + k) % 24));
        }
        out
    }

    pub fn show(ui: &mut Ui, plot: &DayPlot<'_>) -> DayOutcome {
        let t = theme::tokens(ui.ctx());
        let clicks = Self::nav(ui, t, plot);
        let g = Self::geometry(ui, plot);
        let zig_runs = DayScale::runs(plot.zig, g.floor, g.high);
        let extra_runs = DayScale::runs(plot.extra, g.floor, g.high);
        let step_runs = DayScale::runs(plot.steps, g.floor, g.high);
        Self::legend_row(ui, t, plot, &g, &zig_runs, &extra_runs, &step_runs);
        let marks = DayScale::y_marks(plot.base, g.floor, g.high);
        let labels = marks.clone();
        let x_ticks = Self::x_ticks(plot, &g);
        let x_tick_labels = x_ticks.clone();
        let active_5h_row = plot.active_5h.map(|_| {
            let row_h = ui.text_style_height(&egui::TextStyle::Small) + 6.0;
            ui.allocate_exact_size(
                egui::vec2(ui.available_width().max(1.0), row_h),
                egui::Sense::hover(),
            )
            .0
        });
        let (from, to, hour_x, tall) = (g.from, g.to, g.hour_x, g.tall);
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
            .default_y_bounds(g.foot, g.high * 1.04)
            .reset()
            .x_grid_spacer(move |_| {
                x_ticks
                    .iter()
                    .map(|&(value, hh)| GridMark {
                        value,
                        step_size: if hh.is_multiple_of(3) {
                            3.0 * hour_x
                        } else {
                            hour_x
                        },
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
                x_tick_labels
                    .iter()
                    .find(|(value, _)| (m.value - value).abs() < 1e-6)
                    .filter(|(value, hh)| hh.is_multiple_of(3) && *value < to - 1e-6)
                    .map(|(_, hh)| format!("{hh:02}"))
                    .unwrap_or_default()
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
                Self::draw_plot(p, t, plot, &g, &step_runs, &zig_runs, &extra_runs)
            });
        ui.visuals_mut().override_text_color = prev_text;
        let (y_floor_px, y_strip_px) =
            Self::draw_overlays(ui, t, plot, &g, &shown.transform, active_5h_row);
        let hover = shown.inner.filter(|at| (from..=to).contains(&at.x));
        if let Some(at) = hover {
            let h =
                Whole::count(((at.x - from) / hour_x).floor()).min(g.hours_count.saturating_sub(1));
            if let Some(row) = plot.hours.get(h) {
                let (sh, sm) = (plot.start_hour % 24, plot.start_min % 60);
                shown
                    .response
                    .clone()
                    .on_hover_ui_at_pointer(|ui| Self::hover_tip(ui, sh, sm, row, g.has_builds));
            }
        }
        if let Some(totals) = plot.totals {
            ui.add_space(theme::SMALL_GAP);
            Self::table(ui, plot, totals);
        }
        if !plot.note.is_empty() {
            ui.label(RichText::new(plot.note).color(t.faint));
        }
        DayOutcome {
            response: shown.response,
            hover,
            y_max: shown.transform.bounds().max()[1],
            y_floor_px,
            y_strip_px,
            prev_clicked: clicks.prev,
            next_clicked: clicks.next,
            back_clicked: clicks.back,
        }
    }

    fn draw_plot(
        p: &mut PlotUi<'_>,
        t: &Palette,
        plot: &DayPlot<'_>,
        g: &DayGeom,
        step_runs: &[Vec<[f64; 2]>],
        zig_runs: &[Vec<[f64; 2]>],
        extra_runs: &[Vec<[f64; 2]>],
    ) -> Option<PlotPoint> {
        if let Some(clip) = plot.active_5h {
            Area::between(
                p,
                &[[clip.x0, g.foot], [clip.x1, g.foot]],
                &[[clip.x0, g.high * 1.04], [clip.x1, g.high * 1.04]],
                t.violet,
                0.12,
            );
        }
        let line = |pts: Vec<[f64; 2]>| Line::new("", PlotPoints::from(pts)).allow_hover(false);
        if g.has_builds {
            for (band, colour) in [
                (plot.used, t.sessions),
                (plot.prwatch, t.prwatch),
                (plot.builds, t.builds),
            ] {
                Area::under(p, band, g.floor, colour, 0.85);
                for run in DayScale::runs(band, g.floor, g.high) {
                    p.line(line(run).color(t.bg).width(1.0));
                }
            }
        } else if !plot.prwatch.is_empty() {
            if !plot.used.is_empty() {
                Area::under(p, plot.used, g.floor, t.sessions, 0.35);
            }
            Area::under(p, plot.prwatch, g.floor, t.prwatch, 0.55);
        }
        if !plot.hours.is_empty() {
            p.hline(
                HLine::new("", g.strip_top)
                    .color(t.edge)
                    .width(1.0)
                    .allow_hover(false),
            );
        }
        Self::bars(p, t, plot.hours, g);
        for (path, colour, dashed) in [
            (plot.calendar, t.faint, false),
            (plot.allowed, t.muted, true),
        ] {
            for run in DayScale::runs(path, g.floor, g.high) {
                p.line(line(run.clone()).color(t.bg).width(4.0));
                let l = line(run).color(colour).width(1.5);
                p.line(if dashed {
                    l.style(LineStyle::Dashed { length: 6.0 })
                } else {
                    l
                });
            }
        }
        let pause_runs = DayScale::runs(plot.pause, g.floor, g.high);
        let go_on_runs = DayScale::runs(plot.go_on, g.floor, g.high);
        WeekChart::day_limits(p, &pause_runs, &go_on_runs, plot.lit_line);
        for run in step_runs {
            p.line(
                line(run.clone())
                    .color(t.red.gamma_multiply(0.8))
                    .width(Self::line_width(plot.lit_line, "steps"))
                    .style(LineStyle::Dashed { length: 4.0 }),
            );
        }
        for run in zig_runs {
            p.line(
                line(run.clone())
                    .color(plot.week_colour.gamma_multiply(0.8))
                    .width(1.5)
                    .style(LineStyle::Dotted { spacing: 5.0 }),
            );
        }
        if let Some(top) = DayScale::hundred(plot.base, g.high) {
            p.hline(
                HLine::new("", top)
                    .color(t.red.gamma_multiply(0.8))
                    .width(1.0)
                    .style(LineStyle::Dashed { length: 4.0 }),
            );
        }
        Self::draw_marks(p, t, plot, g, extra_runs);
        let at = p.response().hover_pos().map(|pos| p.plot_from_screen(pos));
        if let Some(at) = at.filter(|at| (g.from..=g.to).contains(&at.x)) {
            p.vline(VLine::new("", at.x).color(t.faint).width(1.0));
        }
        at
    }

    fn draw_marks(
        p: &mut PlotUi<'_>,
        t: &Palette,
        plot: &DayPlot<'_>,
        g: &DayGeom,
        extra_runs: &[Vec<[f64; 2]>],
    ) {
        let line = |pts: Vec<[f64; 2]>| Line::new("", PlotPoints::from(pts)).allow_hover(false);
        if let Some(at) = plot.cross {
            p.vline(
                VLine::new("", at[0])
                    .color(plot.week_colour.gamma_multiply(0.7))
                    .width(1.0)
                    .style(LineStyle::Dashed { length: 4.0 }),
            );
            p.points(
                Points::new("", vec![at])
                    .shape(MarkerShape::Circle)
                    .radius(5.0)
                    .filled(false)
                    .color(plot.week_colour),
            );
        }
        for run in extra_runs {
            p.line(line(run.clone()).color(t.violet).width(2.0));
        }
        for run in DayScale::runs(plot.five_h_ladder, g.floor, g.high) {
            p.line(line(run).allow_band(false).color(t.violet).width(1.5));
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
            if let Some(room) = plot.room {
                Self::room_bar(p, t, room, last, plot.week_colour);
            }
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
        }
    }

    fn draw_overlays(
        ui: &mut Ui,
        t: &Palette,
        plot: &DayPlot<'_>,
        g: &DayGeom,
        tr: &PlotTransform,
        active_5h_row: Option<Rect>,
    ) -> (f32, Option<f32>) {
        let plot_left = tr.position_from_point(&PlotPoint::new(g.from, g.floor)).x;
        let plot_right = tr.position_from_point(&PlotPoint::new(g.to, g.floor)).x;
        let y_floor_px = tr.position_from_point(&PlotPoint::new(g.from, g.floor)).y;
        let y_strip_px = if plot.hours.is_empty() {
            None
        } else {
            let y = tr
                .position_from_point(&PlotPoint::new(g.from, g.strip_top))
                .y;
            let text_size = ui.fonts_mut(|f| {
                f.layout_no_wrap("Each hour".into(), regular(SMALL), t.faint)
                    .size()
            });
            let rect = Rect::from_min_size(Pos2::new(plot_left + 4.0, y + 2.0), text_size);
            ui.new_child(egui::UiBuilder::new().max_rect(rect)).add(
                egui::Label::new(
                    RichText::new("Each hour")
                        .font(regular(SMALL))
                        .color(t.faint),
                )
                .selectable(false),
            );
            Some(y)
        };
        if let (Some(clip), Some(row_rect)) = (plot.active_5h, active_5h_row) {
            let x0 = tr
                .position_from_point(&PlotPoint::new(clip.x0, g.floor))
                .x
                .clamp(plot_left, plot_right);
            let x1 = tr
                .position_from_point(&PlotPoint::new(clip.x1, g.floor))
                .x
                .clamp(plot_left, plot_right);
            let bracket_y = row_rect.bottom() - 3.0;
            let stroke = Stroke::new(1.5, t.violet);
            ui.painter()
                .line_segment([Pos2::new(x0, bracket_y), Pos2::new(x1, bracket_y)], stroke);
            if clip.left_in {
                ui.painter().line_segment(
                    [Pos2::new(x0, bracket_y), Pos2::new(x0, row_rect.bottom())],
                    stroke,
                );
            }
            if clip.right_in {
                ui.painter().line_segment(
                    [Pos2::new(x1, bracket_y), Pos2::new(x1, row_rect.bottom())],
                    stroke,
                );
            }
            let words = format!("Active 5h · {:.0} %", clip.used.round());
            let size = ui.fonts_mut(|f| {
                f.layout_no_wrap(words.clone(), semibold(SMALL), t.violet)
                    .size()
            });
            let max_x = (plot_right - size.x).max(plot_left);
            let x = (x0.midpoint(x1) - size.x / 2.0).clamp(plot_left, max_x);
            let label_rect = Rect::from_min_size(Pos2::new(x, row_rect.top()), size);
            ui.new_child(egui::UiBuilder::new().max_rect(label_rect))
                .add(
                    egui::Label::new(RichText::new(words).font(semibold(SMALL)).color(t.violet))
                        .selectable(false),
                );
        }
        Self::draw_five_h_label(ui, t, plot, g, tr, plot_left, plot_right);
        (y_floor_px, y_strip_px)
    }

    fn draw_five_h_label(
        ui: &mut Ui,
        t: &Palette,
        plot: &DayPlot<'_>,
        g: &DayGeom,
        tr: &PlotTransform,
        plot_left: f32,
        plot_right: f32,
    ) {
        let (Some(clip), Some(label)) = (plot.active_5h, plot.five_h_label) else {
            return;
        };
        let Some(&[_, y0_day]) = plot.five_h_ladder.first() else {
            return;
        };
        if y0_day < g.floor || y0_day > g.high {
            return;
        }
        let x0 = tr
            .position_from_point(&PlotPoint::new(clip.x0, g.floor))
            .x
            .clamp(plot_left, plot_right);
        let x1 = tr
            .position_from_point(&PlotPoint::new(clip.x1, g.floor))
            .x
            .clamp(plot_left, plot_right);
        let rung_y = tr.position_from_point(&PlotPoint::new(clip.x0, y0_day)).y;
        let size = ui.fonts_mut(|f| {
            f.layout_no_wrap(label.to_string(), semibold(SMALL), t.violet)
                .size()
        });
        let max_x = (plot_right - size.x).max(plot_left);
        let x = (x0.midpoint(x1) - size.x / 2.0).clamp(plot_left, max_x);
        let above_y = rung_y - size.y - 3.0;
        let y = if above_y >= tr.frame().top() + 2.0 {
            above_y
        } else {
            rung_y + 3.0
        };
        let label_rect = Rect::from_min_size(Pos2::new(x, y), size);
        ui.new_child(egui::UiBuilder::new().max_rect(label_rect))
            .add(
                egui::Label::new(RichText::new(label).font(semibold(SMALL)).color(t.violet))
                    .selectable(false),
            );
    }

    fn room_bar(plot: &mut PlotUi<'_>, t: &Palette, room: DayRoom, now: [f64; 2], week: Color32) {
        let [x, y] = now;
        let bar = |a: f64, b: f64| {
            Line::new("", PlotPoints::from(vec![[x, a], [x, b]]))
                .width(8.0)
                .allow_hover(false)
        };
        plot.line(bar(y, y + room.running).color(week.gamma_multiply(0.7)));
        plot.line(
            bar(y + room.running, y + room.running + room.cost).color(if room.fits {
                t.green
            } else {
                t.red
            }),
        );
        if let Some(ring) = room.ring {
            plot.line(
                Line::new(
                    "",
                    PlotPoints::from(vec![[x, y + room.running + room.cost], ring]),
                )
                .color(t.red)
                .width(1.0)
                .style(LineStyle::Dotted { spacing: 4.0 }),
            );
            plot.points(
                Points::new("", vec![ring])
                    .shape(MarkerShape::Circle)
                    .radius(5.0)
                    .filled(false)
                    .color(t.violet),
            );
        }
    }

    fn bars(p: &mut PlotUi<'_>, t: &Palette, rows: &[DayHour], g: &DayGeom) {
        if rows.is_empty() {
            return;
        }
        let most = rows
            .iter()
            .map(|h| {
                if g.has_builds {
                    h.builds + h.prwatch + h.sessions
                } else {
                    h.prwatch + h.sessions
                }
            })
            .fold(1e-9, f64::max);
        let mut base = vec![g.foot; rows.len()];
        let all = [
            (
                "Builds",
                t.builds,
                (|h: &DayHour| h.builds) as fn(&DayHour) -> f64,
            ),
            ("PR Watch", t.prwatch, |h| h.prwatch),
            ("Your sessions", t.sessions, |h| h.sessions),
        ];
        let series = if g.has_builds { &all[..] } else { &all[1..] };
        for &(name, colour, pick) in series {
            let bars = rows
                .iter()
                .enumerate()
                .map(|(n, h)| {
                    let tall = pick(h) / most * g.strip;
                    let bar = Bar::new(
                        g.from + (n.to_f64().unwrap_or_default() + 0.5) * g.hour_x,
                        tall,
                    )
                    .width(g.hour_x * 0.8)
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

    fn hover_tip(
        ui: &mut Ui,
        start_hour: usize,
        start_min: usize,
        row: &DayHour,
        has_builds: bool,
    ) {
        let t = theme::tokens(ui.ctx());
        ui.label(
            RichText::new(format!(
                "{:02}:{:02} to {:02}:{:02}",
                (start_hour + row.hour) % 24,
                start_min,
                (start_hour + row.hour + 1) % 24,
                start_min
            ))
            .font(semibold(SMALL))
            .color(t.text),
        );
        egui::Grid::new("day chart hour")
            .num_columns(2)
            .spacing([12.0, 2.0])
            .show(ui, |ui| {
                let rows: Vec<(&str, f64, Color32)> = if has_builds {
                    vec![
                        ("Builds", row.builds, t.builds),
                        ("PR Watch", row.prwatch, t.prwatch),
                        ("Your sessions", row.sessions, t.sessions),
                    ]
                } else {
                    vec![
                        ("PR Watch", row.prwatch, t.prwatch),
                        ("Your sessions", row.sessions, t.sessions),
                    ]
                };
                for (name, val, colour) in rows {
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

    fn table(ui: &mut Ui, plot: &DayPlot<'_>, totals: DayTotals) {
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
                    ("PR Watch", t.prwatch, totals.prwatch, totals.max_prwatch),
                    (
                        "Your sessions",
                        t.sessions,
                        totals.sessions,
                        totals.max_sessions,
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
                    RichText::new(format!("{:.1} %", totals.total))
                        .font(semibold(BODY))
                        .color(t.text),
                );
                ui.label(RichText::new(format!("{:.1} %", totals.max_total)).color(t.muted));
                ui.end_row();
            });
    }
}
