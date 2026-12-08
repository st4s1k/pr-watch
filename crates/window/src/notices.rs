use crate::pane::Pane;
use crate::panel::{BannerButton, PanelAnswer, PanelTone};
use crate::panelstate::PanelGo;
use eframe::egui::{Align, Frame, Layout, Margin, RichText, Ui};
use prw_ui::theme;
use prw_ui::widgets;

pub struct Notices<'a> {
    pub answer: &'a PanelAnswer,
}

impl Notices<'_> {
    pub fn any(&self) -> bool {
        self.answer.pause_note.is_some()
            || self.answer.provider_note.is_some()
            || self.answer.banner.is_some()
    }

    pub fn ui(&self, ui: &mut Ui) -> Option<PanelGo> {
        let t = theme::tokens(ui.ctx());
        let mut go = None;
        ui.spacing_mut().item_spacing.y = 0.0;
        if let Some(note) = &self.answer.pause_note {
            Self::strip(ui, t.raised, |ui| {
                ui.label(RichText::new(&note.text).color(t.text));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if widgets::link(ui, "Got it", false).clicked() {
                        go = Some(PanelGo::NoteSeen);
                    }
                    if let Some(back) = &note.back {
                        if widgets::link(ui, &back.text, false).clicked() {
                            go = Some(PanelGo::Back(back.seconds));
                        }
                    }
                });
            });
        }
        if let Some(note) = &self.answer.provider_note {
            Self::strip(ui, t.raised, |ui| {
                ui.label(RichText::new(&note.text).color(t.text));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if widgets::link(ui, "Got it", false).clicked() {
                        go = Some(PanelGo::ProviderNoteSeen);
                    }
                    if widgets::link(ui, "AI provider settings", false).clicked() {
                        go = Some(PanelGo::ProviderSettings);
                    }
                });
            });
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
            Self::strip(ui, fill, |ui| {
                let said = ui.label(RichText::new(&banner.text).color(ink));
                if !banner.detail.is_empty() {
                    said.on_hover_text(&banner.detail);
                    ui.label(RichText::new(&banner.detail).color(t.muted));
                }
                match banner.button {
                    BannerButton::Settings => {
                        if widgets::link(ui, "Open Settings", false).clicked() {
                            go = Some(PanelGo::Pane(Pane::Settings));
                        }
                    }
                    BannerButton::Take => {
                        if widgets::link(ui, "Run it from here", false).clicked() {
                            go = Some(PanelGo::Take);
                        }
                    }
                    BannerButton::None => {}
                }
            });
        }
        go
    }

    fn strip(ui: &mut Ui, fill: eframe::egui::Color32, add: impl FnOnce(&mut Ui)) {
        Frame::new()
            .fill(fill)
            .inner_margin(Margin::symmetric(theme::DETAIL_PAD_X, theme::SMALL_MARGIN))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(add);
            });
    }
}
