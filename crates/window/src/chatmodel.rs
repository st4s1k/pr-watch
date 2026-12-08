use crate::myprs::null_default;
use eframe::egui::{Popup, RichText, Ui};
use prw_ui::controls;
use prw_ui::theme;
use prw_ui::widgets;
use serde::Deserialize;

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Offer {
    #[serde(deserialize_with = "null_default")]
    pub id: String,
    #[serde(deserialize_with = "null_default")]
    pub name: String,
    #[serde(deserialize_with = "null_default")]
    pub efforts: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct ChatModel {
    #[serde(deserialize_with = "null_default")]
    pub id: String,
    #[serde(deserialize_with = "null_default")]
    pub effort: String,
    #[serde(deserialize_with = "null_default")]
    pub face: String,
    #[serde(deserialize_with = "null_default")]
    pub models: Vec<Offer>,
    #[serde(deserialize_with = "null_default")]
    pub restart: bool,
}

impl ChatModel {
    fn picked(&self) -> Option<&Offer> {
        self.models.iter().find(|one| one.id == self.id)
    }

    fn efforts(&self) -> Vec<&str> {
        if let Some(offer) = self.picked() {
            return offer.efforts.iter().map(String::as_str).collect();
        }
        let mut all: Vec<&str> = Vec::new();
        for effort in self.models.iter().flat_map(|one| &one.efforts) {
            if all.iter().all(|seen| *seen != effort.as_str()) {
                all.push(effort);
            }
        }
        all
    }

    pub fn take(&mut self, id: &str, effort: &str) {
        self.id = id.to_string();
        self.effort = effort.to_string();
        let name = self.picked().map_or("Default", |offer| offer.name.as_str());
        let effort = if effort.is_empty() { "default" } else { effort };
        self.face = format!("{name} \u{b7} {effort}");
    }

    fn with_model(&self, offer: &Offer) -> (String, String) {
        let effort = if offer.efforts.contains(&self.effort) {
            self.effort.clone()
        } else {
            offer.efforts.first().cloned().unwrap_or_default()
        };
        (offer.id.clone(), effort)
    }
}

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
            response = response.on_hover_text("Applies from the next reply.");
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
