use crate::usage::{
    CachedLegend, CachedWeek, ChartView, DaySeries, FiveHourSeries, UsageDrawCache, UsageSource,
    WeekSeries,
};
use crate::usagepane::UsageGo;
use eframe::egui::{self, Color32, RichText, Ui};
use num_traits::ToPrimitive;
use prw_ui::daychart::{DayChart, DayClip, DayHour, DayPlot, DayTotals};
use prw_ui::fivehourchart::{FiveHourChart, FiveHourPlot};
use prw_ui::theme::{self, regular, semibold, Palette, SMALL};
use prw_ui::usage::{legend, Swatch};
use prw_ui::weekchart::{AxisTag, RunOut, SpendBand, WeekChart, WeekPlot};
use std::cell::RefCell;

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
            marks.push(Swatch::dashed("Pause", t.violet));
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
                        five_h_limit: None,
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
                    ui.label(RichText::new("Pause").font(regular(SMALL)).color(t.violet));
                    ui.label(
                        RichText::new(format!("{pause:.1} %"))
                            .font(semibold(SMALL))
                            .color(t.text),
                    );
                    ui.end_row();
                }
            });
    }

    fn active_5h_clip(&self, day: &crate::usage::DaySeries) -> Option<DayClip> {
        let fh = self.source.five_hour.as_ref()?;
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
                builds: 0.0,
                prwatch: h.prwatch,
                sessions: h.sessions,
            })
            .collect();
        let active_5h = self.active_5h_clip(day);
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
            start_min: usize::from(day.start_min),
            end_day: &day.end_day,
            end_hour: usize::from(day.end_hour),
            end_min: usize::from(day.end_min),
            from: day.from,
            to: day.to,
            base: 0.0,
            floor: day.floor,
            high: day.high,
            week_colour: Self::tone_colour(&self.source.week.week_tone, t),
            used: &day.used,
            builds: &[],
            prwatch: &day.prwatch,
            calendar: &day.calendar,
            allowed: &day.allowed,
            pause: &day.pause,
            go_on: &day.go_on,
            steps: &day.steps,
            zig: &[],
            extra: &[],
            extra_label: None,
            cross: None,
            room: None,
            hours: &hours,
            totals: Some(DayTotals {
                total: day.totals.total,
                prwatch: day.totals.prwatch,
                sessions: day.totals.sessions,
                max_total: day.totals.max_total,
                max_prwatch: day.totals.max_prwatch,
                max_sessions: day.totals.max_sessions,
            }),
            active_5h,
            five_h_ladder: &[],
            five_h_label: None,
            lit_line: self.lit_line,
            show_gate_legend: true,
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
            builds_pts: &[],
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
