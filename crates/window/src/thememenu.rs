use crate::appearance::Appearance;
use eframe::egui::{RichText, Ui};
use prw_ui::theme;
use prw_ui::themes::{Mode, Scheme};

pub struct ThemeMenu<'a> {
    pub look: &'a Appearance,
}

impl ThemeMenu<'_> {
    pub fn ui(&self, ui: &mut Ui) -> Option<Appearance> {
        let t = theme::tokens(ui.ctx());
        let mut asked = None;
        ui.label(RichText::new("Mode").color(t.muted));
        for mode in Mode::ALL {
            if ui
                .selectable_label(self.look.mode == mode, mode.label())
                .clicked()
            {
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
                if ui.selectable_label(scheme.id == on, scheme.name).clicked() {
                    asked = Some(self.look.with_theme(dark, scheme.id));
                }
            }
        }
        asked
    }
}
