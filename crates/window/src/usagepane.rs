use crate::folds::Folds;
use crate::panehead::PaneHead;
use crate::usage::{
    CachedKpis, ChartView, SourceKpis, UsageAnswer, UsageDrawCache, UsageKey, UsageSource,
    UsageState,
};
use crate::usagechart::{SourceChartView, UsageChartView};
use crate::usagegate::UsageGate;
use eframe::egui::{
    containers::Sides, scroll_area::ScrollBarVisibility, style::ScrollStyle, Frame, Margin,
    RichText, ScrollArea, Ui,
};
use egui_extras::Column;
use prw_ui::controls::{self, Barred};
use prw_ui::parts::grid;
use prw_ui::tables::TableParts;
use prw_ui::theme::{self, Tone};
use prw_ui::usage::{chart_pick, figures, Figure, FigurePill};
use prw_ui::widgets;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UsageGo {
    Refresh,
    Save(UsageKey, String),
    Gap(Option<String>),
    View(ChartView),
    Source(String),
    Day(i64),
    HoverLine(Option<String>),
    Models,
}

pub struct UsagePane<'a> {
    pub state: &'a UsageState,
    pub folds: &'a mut Folds,
}

impl UsagePane<'_> {
    pub fn ui(&mut self, ui: &mut Ui) -> Option<UsageGo> {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        let mut go = None;
        ui.spacing_mut().item_spacing.y = theme::NO_GAP;
        if let Some(why) = &self.state.failed {
            PaneHead::line(ui, &format!("Usage did not answer: {why}"), t.amber);
        }
        ui.spacing_mut().scroll = ScrollStyle::solid();
        ScrollArea::vertical()
            .id_salt("usage_scroll")
            .scroll_bar_visibility(ScrollBarVisibility::AlwaysVisible)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                Frame::new()
                    .inner_margin(Margin::same(theme::KIT_MARGIN))
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = theme::ROW_GAP;
                        self.body(ui, &mut go);
                    });
            });
        go
    }

    fn first_row(&self, ui: &mut Ui, go: &mut Option<UsageGo>, left: impl FnOnce(&mut Ui)) {
        Sides::new().shrink_left().show(ui, left, |ui| {
            ui.add_space(theme::ICON_BUTTON.x);
            if PaneHead::controls(ui, "Refresh Usage", self.state.is_reading()) {
                *go = Some(UsageGo::Refresh);
            }
        });
    }

    fn body(&mut self, ui: &mut Ui, go: &mut Option<UsageGo>) {
        let t = theme::tokens(ui.ctx());
        let state = self.state;
        let _ = &self.folds;
        let Some(answer) = &state.answer else {
            self.first_row(ui, go, |ui| {
                if state.failed.is_none() {
                    ui.label(RichText::new("Reading Usage…").color(t.muted));
                }
            });
            return;
        };
        self.first_row(ui, go, |ui| {
            ui.label(
                RichText::new(
                    "How much of your plan PR Watch uses. Your own sessions are never held.",
                )
                .color(t.muted),
            );
        });
        if !answer.ok {
            ui.label(RichText::new(&answer.message).color(t.red));
            return;
        }
        ui.add_space(theme::KIT_SECTION_GAP);
        let read = if answer.providers.claude {
            let read = self.read_row(ui, answer, go);
            ui.add_space(theme::KIT_SECTION_GAP);
            read
        } else {
            false
        };
        let controls_on = answer.providers.agy || read;
        if let Some(source) = answer.active_source(state.source.as_deref()) {
            self.sources_section(ui, answer, source, controls_on, go);
        } else {
            Self::legacy_numbers(ui, answer, read);
            if let Some(chart) = &answer.chart {
                ui.add_space(theme::KIT_SECTION_GAP);
                self.legacy_chart(ui, chart, controls_on, answer, go);
            } else {
                ui.add_space(theme::KIT_SECTION_GAP);
                ui.horizontal_wrapped(|ui| {
                    UsageGate::mode_pick(ui, state, &answer.limits, controls_on, go);
                });
            }
        }
        ui.add_space(theme::KIT_SECTION_GAP);
        UsageGate::show(ui, state, &answer.limits, controls_on, go);
        Self::kinds_table(ui, answer, go);
    }

    fn on(&self, key: UsageKey, saved: bool) -> bool {
        self.state.shown(key).map_or(saved, |shown| shown == "true")
    }

    fn refusal(&self, ui: &mut Ui, key: UsageKey) {
        let t = theme::tokens(ui.ctx());
        if let Some(rule) = self.state.refusals.get(&key) {
            ui.label(RichText::new(rule).color(t.red));
        }
    }

    fn name(ui: &mut Ui, words: &str) -> eframe::egui::Response {
        let t = theme::tokens(ui.ctx());
        ui.label(
            RichText::new(words)
                .font(theme::semibold(theme::BODY))
                .color(t.text),
        )
    }

    fn help(ui: &mut Ui, words: &str) {
        let t = theme::tokens(ui.ctx());
        ui.label(RichText::new(words).color(t.muted));
    }

    fn tone(word: &str) -> Tone {
        match word {
            "red" => Tone::Red,
            "amber" => Tone::Amber,
            "green" => Tone::Green,
            "muted" => Tone::Muted,
            _ => Tone::Plain,
        }
    }

    fn read_row(&self, ui: &mut Ui, answer: &UsageAnswer, go: &mut Option<UsageGo>) -> bool {
        let mut on = self.on(UsageKey::Read, answer.read);
        ui.horizontal(|ui| {
            let label = Self::name(ui, "Read my plan's usage");
            if widgets::switch(ui, &mut on, "Read my plan's usage")
                .labelled_by(label.id)
                .changed()
            {
                *go = Some(UsageGo::Save(UsageKey::Read, on.to_string()));
            }
        });
        Self::help(
            ui,
            "With your Claude Code login on this Mac, the numbers /usage shows. Read only; nothing is sent anywhere else.",
        );
        self.refusal(ui, UsageKey::Read);
        on
    }

    fn sources_section(
        &self,
        ui: &mut Ui,
        answer: &UsageAnswer,
        source: &UsageSource,
        controls_on: bool,
        go: &mut Option<UsageGo>,
    ) {
        let t = theme::tokens(ui.ctx());
        if answer.sources.len() > 1 {
            let names: Vec<&str> = answer.sources.iter().map(|s| s.name.as_str()).collect();
            ui.horizontal_wrapped(|ui| {
                Self::name(ui, &source.name);
                ui.label(RichText::new("Source").color(t.muted));
                if let Some(picked) = controls::dropdown_with(
                    ui,
                    "Active source",
                    &source.name,
                    &names,
                    &[],
                    None,
                    &Barred::default(),
                ) {
                    if let Some(next) = answer.sources.iter().find(|s| s.name == picked) {
                        *go = Some(UsageGo::Source(next.id.clone()));
                    }
                }
            });
        } else {
            Self::name(ui, &source.name);
        }
        Self::kpis(ui, &self.state.cache, source);
        if answer.providers.claude {
            if let Some(why) = &answer.failed {
                ui.label(
                    RichText::new(why)
                        .font(theme::semibold(theme::BODY))
                        .color(t.amber),
                );
            }
        }
        ui.add_space(theme::KIT_SECTION_GAP);
        let has_5h = source.five_hour.is_some();
        let view = if !has_5h && self.state.view == ChartView::FiveHour {
            ChartView::Week
        } else {
            self.state.view
        };
        ui.horizontal_wrapped(|ui| {
            if let Some(picked) = chart_pick(ui, view.word(), has_5h) {
                if let Some(next) = ChartView::from_word(picked) {
                    *go = Some(UsageGo::View(next));
                }
            }
            UsageGate::mode_pick(ui, self.state, &answer.limits, controls_on, go);
            if view == ChartView::Week {
                SourceChartView::show_week_legend(ui, &self.state.cache, source);
            }
        });
        ui.add_space(theme::ROW_GAP);
        let chart_go = SourceChartView {
            source,
            view,
            day_start: self.state.day_start,
            lit_line: self.state.lit_line.as_deref(),
            cache: &self.state.cache,
        }
        .show(ui);
        if let Some(next) = chart_go {
            *go = Some(next);
        }
        if answer.sources.len() > 1 {
            ui.add_space(theme::KIT_SECTION_GAP);
            grid(ui, "usage other sources", 2, |ui| {
                for other in &answer.sources {
                    if other.id == source.id {
                        continue;
                    }
                    ui.label(RichText::new(&other.name).color(t.muted));
                    ui.label(RichText::new(&other.summary).color(t.muted));
                    ui.end_row();
                }
            });
        }
    }

    fn build_kpis(kpis: &SourceKpis) -> Vec<Figure> {
        let mut all = Vec::new();
        if let Some(fh) = &kpis.five_hour {
            all.push(Figure {
                name: "5-hour window".into(),
                value: fh.value.clone(),
                tone: Self::tone(&fh.tone),
                pills: Vec::new(),
                note: fh.note.clone(),
            });
        }
        let mut week_pills = Vec::new();
        if !kpis.week.pace.is_empty() {
            week_pills.push(FigurePill {
                words: kpis.week.pace.clone(),
                tone: Self::tone(&kpis.week.pace_tone),
                hover: String::new(),
            });
        }
        if let Some(held) = &kpis.week.held {
            week_pills.push(FigurePill {
                words: held.clone(),
                tone: Self::tone(&kpis.week.held_tone),
                hover: String::new(),
            });
        }
        all.extend([
            Figure {
                name: "This week".into(),
                value: kpis.week.value.clone(),
                tone: Self::tone(&kpis.week.pace_tone),
                pills: week_pills,
                note: kpis.week.note.clone(),
            },
            Figure {
                name: "Calendar".into(),
                value: kpis.calendar.value.clone(),
                tone: Tone::Plain,
                pills: Vec::new(),
                note: kpis.calendar.note.clone(),
            },
            Figure {
                name: "Runs out".into(),
                value: kpis.runs_out.value.clone(),
                tone: Self::tone(&kpis.runs_out.tone),
                pills: Vec::new(),
                note: kpis.runs_out.note.clone(),
            },
        ]);
        all
    }

    fn kpis(ui: &mut Ui, cache: &std::cell::RefCell<UsageDrawCache>, source: &UsageSource) {
        let mut guard = cache.borrow_mut();
        let hit = guard
            .kpis
            .as_ref()
            .is_some_and(|c| c.source_id == source.id && c.read_at == source.read_at);
        if !hit {
            guard.kpis = Some(CachedKpis {
                source_id: source.id.clone(),
                read_at: source.read_at,
                figures: Self::build_kpis(&source.kpis),
            });
        }
        if let Some(cached) = &guard.kpis {
            figures(ui, &cached.figures);
        }
    }

    fn legacy_numbers(ui: &mut Ui, answer: &UsageAnswer, read: bool) {
        let t = theme::tokens(ui.ctx());
        Self::name(ui, "Your plan's usage");
        if answer.providers.claude {
            if let Some(why) = &answer.failed {
                ui.label(
                    RichText::new(why)
                        .font(theme::semibold(theme::BODY))
                        .color(t.amber),
                );
            }
            let lead = read && answer.read && answer.failed.is_none();
            for (at, line) in answer.lines.iter().enumerate() {
                if at == 0 && lead {
                    ui.label(
                        RichText::new(line)
                            .font(theme::semibold(theme::BODY))
                            .color(t.text),
                    );
                } else {
                    ui.label(RichText::new(line).color(t.muted));
                }
            }
            if !answer.head.is_empty() {
                ui.label(RichText::new(&answer.head).color(t.muted));
            }
            if !answer.waits.is_empty() {
                ui.label(RichText::new(&answer.waits).color(t.amber));
            }
        }
        if answer.providers.agy && !answer.agy_line.is_empty() {
            ui.label(RichText::new(&answer.agy_line).color(t.muted));
        }
        if answer.providers.agy && !answer.agy_meters.is_empty() {
            ui.add_space(theme::ROW_GAP);
            TableParts::inset(ui, |ui| {
                TableParts::builder(ui, "agy meters")
                    .column(Column::auto().at_least(theme::KIT_TABLE_COL))
                    .column(Column::remainder().at_least(theme::KIT_TABLE_COL))
                    .column(Column::auto().at_least(theme::KIT_TABLE_COL / 2.0))
                    .header(TableParts::HEAD_HIGH, |mut header| {
                        for name in ["Antigravity pool", "Window", "Remaining"] {
                            header.col(|ui| {
                                TableParts::head_cell(ui);
                                ui.label(RichText::new(name).color(t.muted));
                            });
                        }
                    })
                    .body(|mut body| {
                        for meter in &answer.agy_meters {
                            body.row(TableParts::ROW_HIGH, |mut row| {
                                row.col(|ui| {
                                    ui.label(&meter.group);
                                });
                                row.col(|ui| {
                                    ui.label(RichText::new(&meter.name).color(t.muted));
                                });
                                row.col(|ui| {
                                    ui.label(format!("{:.0} %", meter.remaining_percent));
                                });
                            });
                        }
                    });
            });
        }
    }

    fn legacy_chart(
        &self,
        ui: &mut Ui,
        chart: &crate::usage::UsageChart,
        controls_on: bool,
        answer: &UsageAnswer,
        go: &mut Option<UsageGo>,
    ) {
        let view = match self.state.view {
            ChartView::Day => ChartView::Day,
            ChartView::Week | ChartView::FiveHour => ChartView::Week,
        };
        ui.horizontal_wrapped(|ui| {
            if let Some(picked) = chart_pick(ui, view.word(), false) {
                if let Some(next) = ChartView::from_word(picked) {
                    *go = Some(UsageGo::View(next));
                }
            }
            UsageGate::mode_pick(ui, self.state, &answer.limits, controls_on, go);
        });
        ui.add_space(theme::ROW_GAP);
        let shown = match view {
            ChartView::Day => &chart.day,
            ChartView::Week | ChartView::FiveHour => &chart.week,
        };
        UsageChartView { view: shown }.show(ui);
    }

    fn kinds_table(ui: &mut Ui, answer: &UsageAnswer, go: &mut Option<UsageGo>) {
        let t = theme::tokens(ui.ctx());
        if answer.kinds.is_empty() {
            return;
        }
        ui.add_space(theme::KIT_SECTION_GAP);
        TableParts::inset(ui, |ui| {
            TableParts::builder(ui, "usage kinds")
                .column(Column::auto().at_least(theme::KIT_TABLE_COL))
                .column(Column::remainder().at_least(theme::KIT_TABLE_COL))
                .column(Column::auto().at_least(theme::KIT_TABLE_COL / 2.0))
                .header(TableParts::HEAD_HIGH, |mut header| {
                    for name in ["Session", "Passes", "Share"] {
                        header.col(|ui| {
                            TableParts::head_cell(ui);
                            ui.label(RichText::new(name).color(t.muted));
                        });
                    }
                })
                .body(|body| {
                    body.rows(TableParts::ROW_HIGH, answer.kinds.len(), |mut row| {
                        let kind = &answer.kinds[row.index()];
                        row.col(|ui| {
                            ui.label(&kind.label);
                        });
                        row.col(|ui| {
                            ui.label(RichText::new(&kind.facts).color(t.muted));
                        });
                        row.col(|ui| {
                            ui.label(&kind.share);
                        });
                    });
                });
        });
        ui.add_space(theme::ROW_GAP);
        ui.horizontal_wrapped(|ui| {
            if !answer.spend.is_empty() {
                ui.label(RichText::new(&answer.spend).color(t.muted));
            }
            if widgets::link(ui, "Model per review ›", false).clicked() {
                *go = Some(UsageGo::Models);
            }
        });
    }
}
