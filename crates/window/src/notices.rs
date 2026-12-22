use crate::pane::Pane;
use crate::panel::{BannerButton, PanelAnswer, PanelTone};
use crate::panelstate::PanelGo;
use eframe::egui::{Frame, Margin, RichText, Ui};
use prw_ui::splitrow::SplitRow;
use prw_ui::theme;
use prw_ui::widgets;

pub struct Notices<'a> {
    pub answer: &'a PanelAnswer,
    pub plus_installing: bool,
    pub plus_error: Option<&'a str>,
}

impl Notices<'_> {
    pub fn any(&self) -> bool {
        self.answer.pause_note.is_some()
            || self.answer.provider_note.is_some()
            || self.answer.plus_migration == Some(true)
            || self.answer.banner.is_some()
    }

    pub fn ui(&self, ui: &mut Ui) -> Option<PanelGo> {
        let t = theme::tokens(ui.ctx());
        let mut go = None;
        ui.spacing_mut().item_spacing.y = 0.0;
        if let Some(note) = &self.answer.pause_note {
            Self::strip_frame(ui, t.raised, |ui| {
                let back_w = note
                    .back
                    .as_ref()
                    .map_or(0.0, |back| SplitRow::link_w(ui, &back.text, false));
                let right_w = SplitRow::sum_w(ui, &[back_w, SplitRow::link_w(ui, "Got it", false)]);
                SplitRow::wrap(right_w, theme::KIT_INLINE_WIDTH).show(
                    ui,
                    |ui| {
                        ui.label(RichText::new(&note.text).color(t.text));
                    },
                    |ui| {
                        if let Some(back) = &note.back {
                            if widgets::link(ui, &back.text, false).clicked() {
                                go = Some(PanelGo::Back(back.seconds));
                            }
                        }
                        if widgets::link(ui, "Got it", false).clicked() {
                            go = Some(PanelGo::NoteSeen);
                        }
                    },
                );
            });
        }
        if let Some(note) = &self.answer.provider_note {
            Self::strip_frame(ui, t.raised, |ui| {
                let right_w = SplitRow::sum_w(
                    ui,
                    &[
                        SplitRow::link_w(ui, "AI provider settings", false),
                        SplitRow::link_w(ui, "Got it", false),
                    ],
                );
                SplitRow::wrap(right_w, theme::KIT_INLINE_WIDTH).show(
                    ui,
                    |ui| {
                        ui.label(RichText::new(&note.text).color(t.text));
                    },
                    |ui| {
                        if widgets::link(ui, "AI provider settings", false).clicked() {
                            go = Some(PanelGo::ProviderSettings);
                        }
                        if widgets::link(ui, "Got it", false).clicked() {
                            go = Some(PanelGo::ProviderNoteSeen);
                        }
                    },
                );
            });
        }
        if self.answer.plus_migration == Some(true) {
            if let Some(picked) = self.plus_migration_strip(ui) {
                go = Some(picked);
            }
        }
        if let Some(banner) = &self.answer.banner {
            let (fill, ink) = match banner.tone {
                PanelTone::Amber => (t.raised, t.amber),
                PanelTone::Grey
                | PanelTone::Blue
                | PanelTone::Green
                | PanelTone::Red
                | PanelTone::Plain => (t.red_wash, t.red),
            };
            let press = match banner.button {
                BannerButton::Settings => Some(("Open Settings", PanelGo::Pane(Pane::Settings))),
                BannerButton::Take => Some(("Run it from here", PanelGo::Take)),
                BannerButton::None => None,
            };
            let right_w = press
                .as_ref()
                .map_or(0.0, |(words, _)| SplitRow::link_w(ui, words, false));
            Self::strip_frame(ui, fill, |ui| {
                SplitRow::wrap(right_w, theme::KIT_INLINE_WIDTH).show(
                    ui,
                    |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new(&banner.text).color(ink));
                            if !banner.detail.is_empty() {
                                ui.label(RichText::new(&banner.detail).color(t.muted));
                            }
                        });
                    },
                    |ui| {
                        if let Some((words, asked)) = press {
                            if widgets::link(ui, words, false).clicked() {
                                go = Some(asked);
                            }
                        }
                    },
                );
            });
        }
        go
    }

    fn plus_migration_strip(&self, ui: &mut Ui) -> Option<PanelGo> {
        let t = theme::tokens(ui.ctx());
        let mut go = None;
        Self::strip_frame(ui, t.raised, |ui| {
            let right_w = if self.plus_installing {
                SplitRow::link_w(ui, "Installing PR Watch Plus\u{2026}", false)
                    + theme::SPINNER_SMALL
                    + theme::SMALL_GAP
            } else {
                SplitRow::sum_w(
                    ui,
                    &[
                        SplitRow::link_w(ui, "Install PR Watch Plus", false),
                        SplitRow::link_w(ui, "Keep reviews only", false),
                    ],
                )
            };
            SplitRow::wrap(right_w, theme::KIT_INLINE_WIDTH).show(
                ui,
                |ui| {
                    ui.label(
                        RichText::new(
                            "My PRs and Jira tickets moved to PR Watch Plus. Your settings and data are safe.",
                        )
                        .color(t.text),
                    );
                },
                |ui| {
                    if self.plus_installing {
                        prw_ui::spin::Spin::spinner(ui, theme::SPINNER_SMALL, t.muted);
                        ui.label(RichText::new("Installing PR Watch Plus\u{2026}").color(t.muted));
                    } else {
                        if widgets::link(ui, "Install PR Watch Plus", false).clicked() {
                            go = Some(PanelGo::InstallPlus);
                        }
                        if widgets::link(ui, "Keep reviews only", false).clicked() {
                            go = Some(PanelGo::DismissPlusMigration);
                        }
                    }
                },
            );
            if let Some(why) = self.plus_error.filter(|_| !self.plus_installing) {
                ui.add_space(theme::ROW_GAP);
                ui.label(RichText::new(why).color(t.red));
            }
        });
        go
    }

    fn strip_frame(ui: &mut Ui, fill: eframe::egui::Color32, add: impl FnOnce(&mut Ui)) {
        Frame::new()
            .fill(fill)
            .inner_margin(Margin::symmetric(theme::DETAIL_PAD_X, theme::SMALL_MARGIN))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                add(ui);
            });
    }
}
