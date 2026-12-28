use eframe::egui::{Popup, RichText, Ui};
pub use prw_answers::chat::{ChatModel, Offer};
use prw_ui::controls;
use prw_ui::theme;
use prw_ui::widgets;

pub struct ChatModelPicker<'a> {
    pub model: &'a ChatModel,
    pub busy: bool,
    pub waits: bool,
}

impl ChatModelPicker<'_> {
    pub fn show(&self, ui: &mut Ui) -> Option<(String, String)> {
        let face = &self.model.face;
        if face.is_empty() {
            return None;
        }
        let t = theme::tokens(ui.ctx());
        let button =
            controls::chevron_face(face, t).frame_when_inactive(theme::forced_hover(ui.ctx()));
        let mut response = widgets::pending(ui, self.waits, |ui| ui.add(button));
        response = response.accessible_name(face);
        if self.busy || self.model.restart {
            response = widgets::tooltip(response, "Applies from the next reply.");
        }
        Popup::menu(&response)
            .show(|ui| self.menu(ui))
            .and_then(|shown| shown.inner)
    }

    fn menu(&self, ui: &mut Ui) -> Option<(String, String)> {
        let t = theme::tokens(ui.ctx());
        let model = self.model;
        let mut asked = None;
        ui.label(RichText::new("Model").color(t.muted));
        for offer in &model.models {
            if controls::menu_item_checked(ui, &offer.name, offer.id == model.id).clicked() {
                asked = Some(model.with_model(offer));
            }
        }
        ui.separator();
        ui.label(RichText::new("Effort").color(t.muted));
        for effort in model.efforts() {
            if controls::menu_item_checked(ui, effort, effort == model.effort).clicked() {
                asked = Some((model.id.clone(), effort.to_string()));
            }
        }
        asked.filter(|(id, effort)| *id != model.id || *effort != model.effort)
    }
}
