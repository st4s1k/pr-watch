use crate::usage::{
    CachedLegend, CachedWeek, ChartView, DaySeries, FiveHourSeries, UsageDrawCache, UsageMark,
    UsageSource, UsageView, WeekSeries,
};
use crate::usagepane::UsageGo;
use eframe::egui::{self, pos2, Align2, Color32, RichText, Stroke, Ui};
use egui_plot::{
    GridMark, Line, LineStyle, MarkerShape, Plot, PlotPoint, PlotPoints, Points, Text, VLine,
};
use num_traits::ToPrimitive;
use prw_ui::area::Area;
use prw_ui::daychart::{DayChart, DayClip, DayHour, DayPlot, DayTotals};
use prw_ui::fivehourchart::{FiveHourChart, FiveHourPlot};
use prw_ui::theme::{self, regular, semibold, Palette, SMALL};
use prw_ui::usage::{legend, Swatch};
use prw_ui::weekchart::{AxisTag, RunOut, SpendBand, WeekChart, WeekPlot};
use std::cell::{Cell, RefCell};

const NEAR: f64 = 0.06;
const DAY_SECS: i64 = 86_400;

pub struct SourceChartView<'a> {
    pub source: &'a UsageSource,
    pub view: ChartView,
    pub day_start: Option<i64>,
    pub lit_line: Option<&'a str>,
    pub cache: &'a RefCell<UsageDrawCache>,
}

impl SourceChartView<'_> {
    fn tone_colour(tone: &str, t: &Palette) -> Color32 {
        match tone {
            "red" => t.red,
            "amber" => t.amber,
            "green" => t.green,
            "violet" => t.violet,
            _ => t.muted,
        }
    }

    fn week_id(id: &str) -> &'static str {
        match id {
            "claude" => "usage-week-claude",
            "agy-claude" => "usage-week-agy-claude",
            "agy-gemini" => "usage-week-agy-gemini",
            _ => "usage-week-other",
        }
    }

    fn weekday_static(day: &str) -> &'static str {
        match day {
            "Mon" => "Mon",
            "Tue" => "Tue",
            "Wed" => "Wed",
            "Thu" => "Thu",
            "Fri" => "Fri",
            "Sat" => "Sat",
            "Sun" => "Sun",
            _ => "",
        }
    }

    fn day_at(days: &[DaySeries], x: f64) -> Option<(usize, &DaySeries)> {
        days.iter()
            .enumerate()
            .find(|(_, d)| x >= d.from && x <= d.to)
    }

    fn nearest_y(path: &[[f64; 2]], x: f64) -> Option<f64> {
        path.iter()
            .min_by(|a, b| (a[0] - x).abs().total_cmp(&(b[0] - x).abs()))
            .map(|p| p[1])
    }

    fn lit_id() -> egui::Id {
        egui::Id::unique("usage_week_lit_day")
    }

    pub fn show(&self, ui: &mut Ui) -> Option<UsageGo> {
        crate::profile_fn!();
        match self.view {
            ChartView::FiveHour => {
                if let Some(fh) = &self.source.five_hour {
                    self.show_five_hour(ui, fh);
                    None
                } else {
                    self.show_week(ui, &self.source.week)
                }
            }
            ChartView::Day => self.show_day(ui),
            ChartView::Week => self.show_week(ui, &self.source.week),
        }
    }

    pub fn week_legend(ui: &mut Ui, week: &WeekSeries) -> Vec<Swatch> {
        let t = theme::tokens(ui.ctx());
        let mut marks = vec![
            Swatch::line("Week used", Self::tone_colour(&week.week_tone, t)),
            Swatch::line("Calendar", t.faint.gamma_multiply(0.7)),
        ];
        if !week.pause.is_empty() {
            marks.push(Swatch::dashed("Pause", t.amber));
        }
        if !week.go_on.is_empty() {
            marks.push(Swatch::dashed("Go on", t.green));
        }
        if !week.steps.is_empty() {
            marks.push(Swatch::dashed("Workdays", t.red));
        }
        if !week.prwatch.is_empty() {
            marks.push(Swatch::band("PR Watch", t.prwatch));
            marks.push(Swatch::band("Your sessions", t.sessions));
        }
        if !week.zig.is_empty() {
            marks.push(Swatch::dotted("At this pace", t.muted));
        }
        marks
    }

    pub fn show_week_legend(ui: &mut Ui, cache: &RefCell<UsageDrawCache>, source: &UsageSource) {
        let bg = theme::tokens(ui.ctx()).bg;
        let mut guard = cache.borrow_mut();
        let hit = guard.legend.as_ref().is_some_and(|c| {
            c.source_id == source.id && c.read_at == source.read_at && c.theme_bg == bg
        });
        if !hit {
            guard.legend = Some(CachedLegend {
                source_id: source.id.clone(),
                read_at: source.read_at,
                theme_bg: bg,
                swatches: Self::week_legend(ui, &source.week),
            });
        }
        if let Some(cached) = &guard.legend {
            legend(ui, &cached.swatches);
        }
    }

    fn show_week(&self, ui: &mut Ui, week: &WeekSeries) -> Option<UsageGo> {
        let t = theme::tokens(ui.ctx());
        let cached_x = ui.ctx().data(|d| d.get_temp::<f64>(Self::lit_id()));
        let hovered_day = cached_x.and_then(|x| Self::day_at(&self.source.days, x));
        let lit_day = hovered_day.map(|(_, d)| [d.from, d.to]);
        let allowed = hovered_day
            .filter(|(_, d)| d.allowed.len() >= 2)
            .map(|(_, d)| [d.allowed[0], d.allowed[1]]);
        let outcome = {
            let mut guard = self.cache.borrow_mut();
            let entry = match guard.week.take() {
                Some(cached)
                    if cached.source_id == self.source.id
                        && cached.week_start == week.week_start
                        && cached.read_at == self.source.read_at
                        && cached.theme_bg == t.bg =>
                {
                    cached
                }
                _ => CachedWeek {
                    source_id: self.source.id.clone(),
                    week_start: week.week_start,
                    read_at: self.source.read_at,
                    theme_bg: t.bg,
                    plot: WeekPlot {
                        id: Self::week_id(&self.source.id),
                        top: week.top.max(104.0),
                        week_colour: Self::tone_colour(&week.week_tone, t),
                        day_marks: week
                            .day_marks
                            .iter()
                            .map(|(x, label)| (*x, Self::weekday_static(label)))
                            .filter(|(_, label)| !label.is_empty())
                            .collect(),
                        lit_day,
                        staircase: week.steps.clone(),
                        plan_lines: Vec::new(),
                        week_line: week.week_line.clone(),
                        quiet_from: Some(week.quiet_from),
                        free_at: None,
                        pause_line: week.pause.clone(),
                        go_on_line: week.go_on.clone(),
                        spend: week.spend.as_ref().map(|s| SpendBand {
                            base: s.base.clone(),
                            top: s.top.clone(),
                            label: s.label.clone(),
                            end: s.end.as_ref().map(|e| RunOut {
                                x: e.x,
                                label: e.label.clone(),
                            }),
                        }),
                        ring: None,
                        extra: Vec::new(),
                        extra_label: None,
                        allowed,
                        prwatch: week.prwatch.clone(),
                        builds: Vec::new(),
                        used: week.total.clone(),
                        ahead: week.zig.clone(),
                        wait_dot: None,
                        run_out: week.run_out.as_ref().map(|r| RunOut {
                            x: r.x,
                            label: r.label.clone(),
                        }),
                        lit_line: self.lit_line.map(str::to_string),
                        tags: week
                            .tags
                            .iter()
                            .map(|tag| AxisTag {
                                words: tag.words.clone(),
                                colour: Self::tone_colour(&tag.tone, t),
                                y: tag.y,
                            })
                            .collect(),
                    },
                },
            };
            let cached = guard.week.insert(entry);
            cached.plot.lit_day = lit_day;
            cached.plot.allowed = allowed;
            if cached.plot.lit_line.as_deref() != self.lit_line {
                cached.plot.lit_line = self.lit_line.map(str::to_string);
            }
            WeekChart::show(ui, &cached.plot)
        };
        let at = outcome.hover;
        let next_day = at.and_then(|pt| Self::day_at(&self.source.days, pt.x));
        let was_start = hovered_day.map(|(_, d)| d.start);
        let is_start = next_day.map(|(_, d)| d.start);
        ui.ctx().data_mut(|d| match at {
            Some(pt) if next_day.is_some() => {
                d.insert_temp(Self::lit_id(), pt.x);
            }
            _ => {
                d.remove::<f64>(Self::lit_id());
            }
        });
        if was_start != is_start {
            ui.ctx().request_repaint();
        }
        let mut clicked = None;
        if let Some(pt) = at {
            let day = next_day.map(|(_, d)| d);
            if outcome.response.clicked() {
                if let Some(d) = day {
                    clicked = Some(UsageGo::Day(d.start));
                }
            }
            outcome.response.on_hover_ui_at_pointer(|ui| {
                Self::week_hover(ui, week, pt.x, day);
            });
        }
        clicked
    }

    fn week_hover(ui: &mut Ui, week: &WeekSeries, x: f64, day: Option<&DaySeries>) {
        let t = theme::tokens(ui.ctx());
        if let Some(d) = day {
            ui.label(RichText::new(&d.label).font(semibold(SMALL)).color(t.text));
            ui.label(
                RichText::new(format!(
                    "{:.1} % used that day (PR Watch {:.1} %, Your sessions {:.1} %)",
                    d.totals.total, d.totals.prwatch, d.totals.sessions
                ))
                .font(regular(SMALL))
                .color(t.muted),
            );
            ui.separator();
        }
        egui::Grid::new(("usage week hover", &week.week_start))
            .num_columns(2)
            .spacing(theme::GAP)
            .show(ui, |ui| {
                if let Some(u) = Self::nearest_y(&week.total, x) {
                    ui.label(RichText::new("Used").font(regular(SMALL)).color(t.muted));
                    ui.label(
                        RichText::new(format!("{u:.1} %"))
                            .font(semibold(SMALL))
                            .color(t.text),
                    );
                    ui.end_row();
                }
                if let Some(p) = Self::nearest_y(&week.prwatch, x) {
                    ui.label(
                        RichText::new("PR Watch")
                            .font(regular(SMALL))
                            .color(t.prwatch),
                    );
                    ui.label(
                        RichText::new(format!("{p:.1} %"))
                            .font(semibold(SMALL))
                            .color(t.text),
                    );
                    ui.end_row();
                }
                if let Some(s) = Self::nearest_y(&week.sessions, x) {
                    ui.label(
                        RichText::new("Your sessions")
                            .font(regular(SMALL))
                            .color(t.sessions),
                    );
                    ui.label(
                        RichText::new(format!("{s:.1} %"))
                            .font(semibold(SMALL))
                            .color(t.text),
                    );
                    ui.end_row();
                }
                if let Some(pause) = Self::nearest_y(&week.pause, x) {
                    ui.label(RichText::new("Pause").font(regular(SMALL)).color(t.amber));
                    ui.label(
                        RichText::new(format!("{pause:.1} %"))
                            .font(semibold(SMALL))
                            .color(t.text),
                    );
                    ui.end_row();
                }
            });
    }

    fn show_day(&self, ui: &mut Ui) -> Option<UsageGo> {
        let t = theme::tokens(ui.ctx());
        if self.source.days.is_empty() {
            ui.label(RichText::new("No day snapshots yet.").color(t.muted));
            return None;
        }
        let idx = self
            .day_start
            .and_then(|start| self.source.days.iter().position(|d| d.start == start))
            .or_else(|| self.source.days.iter().position(|d| d.today))
            .unwrap_or(self.source.days.len().saturating_sub(1));
        let day = &self.source.days[idx];
        let prev = idx
            .checked_sub(1)
            .map(|i| self.source.days[i].short.as_str());
        let next = self.source.days.get(idx + 1).map(|d| d.short.as_str());
        let hours: Vec<DayHour> = day
            .hours
            .iter()
            .map(|h| DayHour {
                hour: usize::from(h.hour),
                total: h.total,
                prwatch: h.prwatch,
                sessions: h.sessions,
            })
            .collect();
        let active_5h = self.source.five_hour.as_ref().and_then(|fh| {
            let day_end = if day.end > day.start {
                day.end
            } else {
                day.start + DAY_SECS
            };
            if fh.end <= day.start || fh.start >= day_end {
                return None;
            }
            let span_s = (day_end - day.start).max(1).to_f64().unwrap_or(86_400.0);
            let to_x = |ts: i64| {
                day.from + (ts - day.start).to_f64().unwrap_or(0.0) / span_s * (day.to - day.from)
            };
            let x0 = to_x(fh.start).max(day.from);
            let x1 = to_x(fh.end).min(day.to);
            (x1 > x0).then_some(DayClip {
                x0,
                x1,
                left_in: fh.start >= day.start,
                right_in: fh.end <= day_end,
                used: fh.used,
            })
        });
        let plot_id = match self.source.id.as_str() {
            "claude" => "usage-day-claude",
            "agy-claude" => "usage-day-agy-claude",
            "agy-gemini" => "usage-day-agy-gemini",
            _ => "usage-day-other",
        };
        let plot = DayPlot {
            id: plot_id,
            title: &day.label,
            prev,
            next,
            start_hour: usize::from(day.start_hour),
            from: day.from,
            to: day.to,
            base: day.base,
            floor: day.floor,
            high: day.high,
            week_colour: Self::tone_colour(&self.source.week.week_tone, t),
            used: &day.used,
            prwatch: &day.prwatch,
            calendar: &day.calendar,
            allowed: &day.allowed,
            pause: &day.pause,
            go_on: &day.go_on,
            steps: &day.steps,
            zig: &[],
            hours: &hours,
            totals: DayTotals {
                total: day.totals.total,
                prwatch: day.totals.prwatch,
                sessions: day.totals.sessions,
                max_total: day.totals.max_total,
                max_prwatch: day.totals.max_prwatch,
                max_sessions: day.totals.max_sessions,
            },
            active_5h,
            lit_line: self.lit_line,
            note: &day.note,
        };
        let out = DayChart::show(ui, &plot);
        if out.prev_clicked {
            if let Some(i) = idx.checked_sub(1) {
                return Some(UsageGo::Day(self.source.days[i].start));
            }
        }
        if out.next_clicked {
            if let Some(d) = self.source.days.get(idx + 1) {
                return Some(UsageGo::Day(d.start));
            }
        }
        if out.back_clicked {
            return Some(UsageGo::View(ChartView::Week));
        }
        None
    }

    fn show_five_hour(&self, ui: &mut Ui, fh: &FiveHourSeries) {
        let ticks: [String; 6] =
            std::array::from_fn(|i| fh.ticks.get(i).cloned().unwrap_or_else(|| format!("+{i}h")));
        let plot_id = match self.source.id.as_str() {
            "claude" => "usage-5h-claude",
            "agy-claude" => "usage-5h-agy-claude",
            "agy-gemini" => "usage-5h-agy-gemini",
            _ => "usage-5h-other",
        };
        let plot = FiveHourPlot {
            id: plot_id,
            start_ms: fh.start * 1000,
            now_h: fh.now_h,
            used: fh.used,
            pace_now: fh.pace_now,
            reset_hm: &fh.reset_hm,
            ticks: &ticks,
            used_pts: &fh.used_pts,
            prwatch_pts: &fh.prwatch_pts,
            has_split: fh.has_split,
            summary: &fh.summary,
        };
        let _ = FiveHourChart::show(ui, &plot);
        let t = theme::tokens(ui.ctx());
        if fh.has_split {
            ui.label(
                RichText::new(format!(
                    "PR Watch {:.0} % · Your sessions {:.0} %",
                    fh.prwatch_pct, fh.sessions_pct
                ))
                .color(t.muted),
            );
        }
    }
}

pub struct UsageChartView<'a> {
    pub view: &'a UsageView,
}

impl UsageChartView<'_> {
    pub fn swatches(&self, ui: &Ui) -> Vec<Swatch> {
        let t = theme::tokens(ui.ctx());
        let view = self.view;
        let mut all = vec![Swatch::dashed("Budget line", t.amber)];
        if view.resume.is_some() {
            all.push(Swatch::dashed("Goes on at", t.green));
        }
        all.push(Swatch::line("Use so far", t.green));
        if view.zig.is_some() {
            all.push(Swatch::dotted("At its usual pace", t.muted));
        }
        if !view.rings.is_empty() {
            all.push(Swatch::ring("Pauses and goes on", t.amber));
        }
        all
    }

    pub fn show(&self, ui: &mut Ui) {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        ui.horizontal_wrapped(|ui| legend(ui, &self.swatches(ui)));
        ui.add_space(theme::ROW_GAP);
        self.plot(ui);
        for text in &self.view.texts {
            let colour = if text.starts_with("runs out") {
                t.red
            } else {
                t.muted
            };
            ui.label(RichText::new(text).color(colour));
        }
    }

    fn time_on(p: &mut egui_plot::PlotUi<'_>, mark: &UsageMark, top: f64, colour: egui::Color32) {
        WeekChart::dashed_line(p, vec![[mark.x, 0.0], [mark.x, top]], colour, 1.0);
        let at = Align2::CENTER_TOP;
        let word = RichText::new(&mark.time).color(colour);
        p.text(Text::new("", PlotPoint::new(mark.x.clamp(8.0, 92.0), top), word).anchor(at));
    }

    fn plot(&self, ui: &mut Ui) {
        let t = theme::tokens(ui.ctx());
        let view = self.view;
        let (xticks, yticks) = (&view.xticks, &view.yticks);
        let held = Cell::new(None::<f64>);
        let pointer = &held;
        let span = (view.ymax - view.ymin).max(1.0);
        let ticks: Vec<String> = yticks.iter().map(|y| WeekChart::percent(*y)).collect();
        let held_widest = format!("{:.1} %", view.ymax);
        let words = ticks.iter().chain([&held_widest]).map(String::as_str);
        let axis_width = WeekChart::axis_width(ui, words);
        let bottom = WeekChart::inset_floor(ui, view.ymin, view.ymax, theme::USAGE_PLOT_HIGH);
        let prev = ui.visuals().override_text_color;
        ui.visuals_mut().override_text_color = Some(t.faint);
        let shown = Plot::new((
            "usage chart",
            &view.name,
            view.ymin.to_bits(),
            view.ymax.to_bits(),
        ))
        .height(theme::USAGE_PLOT_HIGH)
        .show_background(false)
        .allow_drag(false)
        .allow_zoom(false)
        .allow_scroll(false)
        .allow_boxed_zoom(false)
        .allow_double_click_reset(false)
        .show_crosshair(false)
        .grid_color(t.hair)
        .y_axis_min_width(axis_width)
        .default_x_bounds(0.0, 100.0)
        .default_y_bounds(bottom, view.ymax)
        .reset()
        .x_grid_spacer(move |_| {
            xticks
                .iter()
                .map(|tick| GridMark {
                    value: tick.x,
                    step_size: 100.0,
                })
                .collect()
        })
        .y_grid_spacer(move |_| {
            yticks
                .iter()
                .map(|y| GridMark {
                    value: *y,
                    step_size: span,
                })
                .collect()
        })
        .x_axis_formatter(move |mark, _| {
            xticks
                .iter()
                .find(|tick| (tick.x - mark.value).abs() < 0.01)
                .map(|tick| tick.label.clone())
                .unwrap_or_default()
        })
        .y_axis_formatter(move |mark, _| match pointer.get() {
            Some(y) if (y - mark.value).abs() < NEAR * span => String::new(),
            _ if yticks.iter().any(|y| (y - mark.value).abs() < 0.01) => {
                WeekChart::percent(mark.value)
            }
            _ => String::new(),
        })
        .show(ui, |p| {
            let line = |points: &[[f64; 2]]| {
                Line::new("", PlotPoints::from(points.to_vec())).allow_hover(false)
            };
            p.line(
                line(&view.budget)
                    .color(t.amber)
                    .width(2.0)
                    .style(LineStyle::Dashed { length: 6.0 }),
            );
            if let Some(&[x, y]) = view.budget.get(view.budget.len().saturating_sub(1) * 4 / 5) {
                let word = RichText::new("budget").color(t.amber);
                let at = PlotPoint::new(x, y + span * 0.05);
                p.text(Text::new("", at, word).anchor(Align2::CENTER_BOTTOM));
            }
            if let Some(go_on) = &view.resume {
                WeekChart::dashed_line(p, go_on.clone(), t.green, 1.5);
            }
            Area::under(p, &view.used, view.ymin, t.green, 0.18);
            p.line(line(&view.used).color(t.green).width(2.5));
            if let Some(zig) = &view.zig {
                p.line(
                    line(zig)
                        .color(t.muted)
                        .width(1.5)
                        .style(LineStyle::Dotted { spacing: 4.0 }),
                );
            }
            if let (Some(catch), Some([now, _])) = (&view.catch, view.now) {
                let level = catch.y.unwrap_or(view.ymin);
                WeekChart::dashed_line(p, vec![[now, level], [catch.x, level]], t.muted, 1.0);
            }
            if let Some(catch) = &view.catch {
                Self::time_on(p, catch, view.ymax, t.muted);
            }
            if let Some(out) = &view.out {
                Self::time_on(p, out, view.ymax, t.red);
            }
            for ring in &view.rings {
                p.points(
                    Points::new("", vec![[ring.x, ring.y]])
                        .shape(MarkerShape::Circle)
                        .radius(3.5)
                        .filled(false)
                        .color(t.amber),
                );
            }
            if let Some([x, y]) = view.now {
                p.points(
                    Points::new("", vec![[x, y]])
                        .shape(MarkerShape::Circle)
                        .radius(4.0)
                        .filled(true)
                        .color(t.green),
                );
                let word = RichText::new(format!("now {y} %"))
                    .font(semibold(theme::SMALL))
                    .color(t.text);
                let at = PlotPoint::new(x + 1.5, y - span * 0.04);
                p.text(Text::new("", at, word).anchor(Align2::LEFT_TOP));
            }
            let at = p.response().hover_pos().map(|pos| p.plot_from_screen(pos));
            if let Some(at) = at.filter(|at| (0.0..=100.0).contains(&at.x)) {
                p.vline(VLine::new("", at.x).color(t.faint).width(1.0));
                pointer.set(Some(at.y.max(view.ymin)));
            }
        });
        ui.visuals_mut().override_text_color = prev;
        if let Some(y) = held.get() {
            let height = shown.transform.position_from_point_y(y);
            let frame = *shown.transform.frame();
            if (frame.top()..=frame.bottom()).contains(&height) {
                let words = format!("{y:.1} %");
                WeekChart::on_axis(ui, shown.response.rect, height, &words, t.green, false);
                let line = [pos2(frame.left(), height), pos2(frame.right(), height)];
                ui.painter().with_clip_rect(frame).line_segment(
                    line,
                    Stroke::new(theme::KIT_STROKE, t.green.gamma_multiply(0.5)),
                );
            }
        }
    }
}
