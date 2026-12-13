use crate::folds::Folds;
use crate::panehead::PaneHead;
use crate::usage::{ChartView, UsageAnswer, UsageKey, UsageLimits, UsageState};
use crate::usagechart::UsageChartView;
use eframe::egui::{
    containers::Sides, scroll_area::ScrollBarVisibility, style::ScrollStyle, Frame, Margin,
    RichText, ScrollArea, TextEdit, Ui,
};
use egui_extras::Column;
use prw_ui::controls::{self, Barred};
use prw_ui::tables::TableParts;
use prw_ui::theme;
use prw_ui::widgets::{self, FoldNote};
use std::borrow::Cow;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UsageGo {
    Refresh,
    Save(UsageKey, String),
    Gap(Option<String>),
    View(ChartView),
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
        let Some(answer) = &state.answer else {
            self.first_row(ui, go, |ui| {
                if state.failed.is_none() {
                    ui.label(RichText::new("Reading Usage…").color(t.muted));
                }
            });
            return;
        };
        if answer.providers.claude {
            self.first_row(ui, go, |ui| {
                ui.label(
                    RichText::new(
                        "How much of your Claude plan PR Watch uses. Your own sessions are never held.",
                    )
                    .color(t.muted),
                );
            });
            ui.add_space(theme::KIT_SECTION_GAP);
        }
        if !answer.ok {
            if answer.providers.claude {
                ui.label(RichText::new(&answer.message).color(t.red));
            } else {
                self.first_row(ui, go, |ui| {
                    ui.label(RichText::new(&answer.message).color(t.red));
                });
            }
            return;
        }
        let read = if answer.providers.claude {
            let read = self.read_row(ui, answer, go);
            ui.add_space(theme::KIT_SECTION_GAP);
            read
        } else {
            false
        };
        self.numbers(ui, answer, read, !answer.providers.claude, go);
        if answer.providers.claude {
            if let Some(chart) = &answer.chart {
                ui.add_space(theme::KIT_SECTION_GAP);
                self.chart(ui, chart, go);
            }
            ui.add_space(theme::KIT_SECTION_GAP);
            ui.add_enabled_ui(read, |ui| {
                self.budget(ui, &answer.limits, go);
                ui.add_space(theme::KIT_SECTION_GAP);
                self.stops(ui, &answer.limits, go);
            });
            ui.add_space(theme::KIT_SECTION_GAP);
            let fold = Folds::advanced("usage");
            let was = self.folds.open(&fold, false);
            let mut open = was;
            widgets::fold_header(ui, "Advanced", "", FoldNote::default(), None, &mut open);
            if open != was {
                self.folds.keep(&fold, open);
            }
            if open {
                ui.add_space(theme::KIT_SECTION_GAP);
                ui.add_enabled_ui(read, |ui| self.resume(ui, &answer.limits, go));
            }
        }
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
            "With your Claude Code login on this Mac, the numbers /usage shows. Read only; nothing is sent anywhere else. \
Turning it on with no limit set picks Week 20 % and both stops at 90 %.",
        );
        self.refusal(ui, UsageKey::Read);
        on
    }

    fn numbers(
        &self,
        ui: &mut Ui,
        answer: &UsageAnswer,
        read: bool,
        with_refresh: bool,
        go: &mut Option<UsageGo>,
    ) {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        if with_refresh {
            self.first_row(ui, go, |ui| {
                Self::name(ui, "Your plan's usage");
            });
        } else {
            Self::name(ui, "Your plan's usage");
        }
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
        if answer.kinds.is_empty() {
            return;
        }
        ui.add_space(theme::ROW_GAP);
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
                .body(|mut body| {
                    for kind in &answer.kinds {
                        body.row(TableParts::ROW_HIGH, |mut row| {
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
                    }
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

    fn chart(&self, ui: &mut Ui, chart: &crate::usage::UsageChart, go: &mut Option<UsageGo>) {
        crate::profile_fn!();
        let view = self.state.view;
        if let Some(picked) = controls::dropdown_with(
            ui,
            "Chart view",
            view.word(),
            &ChartView::ALL.map(ChartView::word),
            &[],
            None,
            &Barred::default(),
        ) {
            if let Some(next) = ChartView::ALL.into_iter().find(|v| v.word() == picked) {
                *go = Some(UsageGo::View(next));
            }
        }
        ui.add_space(theme::ROW_GAP);
        let shown = match view {
            ChartView::Week => &chart.week,
            ChartView::Day => &chart.day,
        };
        UsageChartView { view: shown }.show(ui);
    }

    fn lists(
        &self,
        ui: &mut Ui,
        window: &LimitList<'_>,
        week: &LimitList<'_>,
        go: &mut Option<UsageGo>,
    ) {
        let t = theme::tokens(ui.ctx());
        ui.horizontal(|ui| {
            ui.label(RichText::new("5-hour window").color(t.muted));
            window.show(self.state, ui, go);
            ui.label(RichText::new("Week").color(t.muted));
            week.show(self.state, ui, go);
        });
        self.refusal(ui, window.key);
        self.refusal(ui, week.key);
    }

    fn budget(&self, ui: &mut Ui, limits: &UsageLimits, go: &mut Option<UsageGo>) {
        crate::profile_fn!();
        Self::name(ui, "PR Watch may use");
        let list = |name, key, saved| LimitList {
            name,
            key,
            saved,
            choices: &limits.shares,
            words: &limits.share_words,
        };
        self.lists(
            ui,
            &list(
                "PR Watch may use, 5-hour window",
                UsageKey::Window,
                limits.window,
            ),
            &list("PR Watch may use, week", UsageKey::Week, limits.week),
            go,
        );
        Self::help(
            ui,
            "PR Watch's own share of your plan, its budget. The week's is spread over the week, so it starts small and is whole about a day before the reset.",
        );
    }

    fn stops(&self, ui: &mut Ui, limits: &UsageLimits, go: &mut Option<UsageGo>) {
        crate::profile_fn!();
        Self::name(ui, "Stop PR Watch when I'm at");
        let stop = |name, key, saved| LimitList {
            name,
            key,
            saved,
            choices: &limits.stops,
            words: &limits.stop_words,
        };
        self.lists(
            ui,
            &stop(
                "Stop PR Watch at, 5-hour window",
                UsageKey::StopWindow,
                limits.stop_window,
            ),
            &stop(
                "Stop PR Watch at, week",
                UsageKey::StopWeek,
                limits.stop_week,
            ),
            go,
        );
        Self::help(
            ui,
            "Counts everything: your sessions, the web, the phone. A pass starts only if it fits under each.",
        );
    }

    fn resume(&self, ui: &mut Ui, limits: &UsageLimits, go: &mut Option<UsageGo>) {
        let t = theme::tokens(ui.ctx());
        Self::name(ui, "Resume and its gap");
        let mut on = self.on(UsageKey::Resume, limits.resume);
        ui.horizontal(|ui| {
            let label = ui.label(RichText::new("Resume").color(t.muted));
            if widgets::switch(ui, &mut on, "Resume")
                .labelled_by(label.id)
                .changed()
            {
                *go = Some(UsageGo::Save(UsageKey::Resume, on.to_string()));
            }
            ui.add_enabled_ui(on, |ui| {
                let label = ui.label(RichText::new("Gap").color(t.muted));
                self.gap(ui, limits, label.id, go);
                ui.label(RichText::new("% of your week").color(t.muted));
            });
        });
        Self::help(
            ui,
            "On: passes stop at the week's budget line and go on once PR Watch's use is the gap under it. The gap is in % of your week.",
        );
        self.refusal(ui, UsageKey::Resume);
        self.refusal(ui, UsageKey::Gap);
    }

    fn gap(
        &self,
        ui: &mut Ui,
        limits: &UsageLimits,
        label: eframe::egui::Id,
        go: &mut Option<UsageGo>,
    ) {
        let kept = self
            .state
            .shown(UsageKey::Gap)
            .map(str::to_string)
            .or_else(|| limits.gap.map(|gap| gap.to_string()))
            .unwrap_or_default();
        let mut text = self.state.gap_draft.clone().unwrap_or_else(|| kept.clone());
        let field = ui
            .add(TextEdit::singleline(&mut text).desired_width(theme::KIT_FIELD_WIDTH / 3.0))
            .labelled_by(label);
        if field.changed() {
            *go = Some(UsageGo::Gap(Some(text.clone())));
        }
        if field.lost_focus() {
            *go = Some(if text.trim() == kept {
                UsageGo::Gap(None)
            } else {
                UsageGo::Save(UsageKey::Gap, text.trim().to_string())
            });
        }
    }
}

struct LimitList<'a> {
    name: &'a str,
    key: UsageKey,
    saved: Option<f64>,
    choices: &'a [u32],
    words: &'a [String],
}

impl<'a> LimitList<'a> {
    fn none(&self) -> &'a str {
        self.words.first().map_or("", String::as_str)
    }

    fn word_of(&self, saved: f64) -> Option<&'a str> {
        let at = self
            .choices
            .iter()
            .position(|&n| (f64::from(n) - saved).abs() < f64::EPSILON)?;
        self.words.get(at + 1).map(String::as_str)
    }

    fn shown(&self, state: &UsageState) -> Cow<'a, str> {
        match (state.shown(self.key), self.saved) {
            (Some(""), _) | (None, None) => Cow::Borrowed(self.none()),
            (Some(value), _) => Cow::Owned(format!("{value} %")),
            (None, Some(saved)) => self
                .word_of(saved)
                .map_or_else(|| Cow::Owned(format!("{saved} %")), Cow::Borrowed),
        }
    }

    fn show(&self, state: &UsageState, ui: &mut Ui, go: &mut Option<UsageGo>) {
        let shown = self.shown(state);
        let barred = Barred::default();
        let name = self.name;
        if let Some(picked) =
            controls::dropdown_with(ui, name, &shown, self.words, &[], None, &barred)
        {
            let number = picked.strip_suffix(" %").unwrap_or_default();
            *go = Some(UsageGo::Save(self.key, number.to_string()));
        }
    }
}
