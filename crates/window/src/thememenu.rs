use crate::appearance::Appearance;
use eframe::egui::{RichText, Ui};
use prw_ui::theme;
use prw_ui::themes::{Mode, Scheme};

pub struct ThemeMenu<'a> {
    pub look: &'a Appearance,
    pub busy: bool,
}

impl ThemeMenu<'_> {
    pub fn ui(&self, ui: &mut Ui) -> Option<Appearance> {
        ui.add_enabled_ui(!self.busy, |ui| self.rows(ui)).inner
    }

    fn rows(&self, ui: &mut Ui) -> Option<Appearance> {
        let t = theme::tokens(ui.ctx());
        let mut asked = None;
        ui.label(RichText::new("Mode").color(t.muted));
        for mode in Mode::ALL {
            let on = self.look.mode == mode;
            let hit = ui.selectable_label(on, mode.label());
            if prw_ui::widgets::chosen(ui, on, hit).clicked() {
                asked = Some(Appearance {
                    mode,
                    ..self.look.clone()
                });
            }
        }
        for (dark, title) in [(true, "Dark theme"), (false, "Light theme")] {
            ui.separator();
            ui.label(RichText::new(title).color(t.muted));
            let on = self.look.of_side(dark).id;
            for scheme in Scheme::of_side(dark) {
                let hit = ui.selectable_label(scheme.id == on, scheme.name);
                if prw_ui::widgets::chosen(ui, scheme.id == on, hit).clicked() {
                    asked = Some(self.look.with_theme(dark, scheme.id));
                }
            }
        }
        asked
    }
}
