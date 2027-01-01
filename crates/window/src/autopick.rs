use crate::prw::Prw;
use crate::reading::Reading;
use crate::settings::{Settings, SettingsAsk};
use eframe::egui::{RichText, Ui};
use prw_answers::settings::{AutoPickResult, ModelsSnapshot};
use prw_ui::controls;
use prw_ui::spin::Spin;
use prw_ui::theme;
use prw_ui::widgets;
use std::sync::mpsc::Receiver;

#[derive(Default)]
pub struct AutoPickState {
    pub done: Option<AutoPickResult>,
    pub failed: Option<String>,
    picking: Option<Receiver<Result<AutoPickResult, String>>>,
    undoing: Option<Receiver<Result<String, String>>>,
}

impl AutoPickState {
    pub fn picking(&self) -> bool {
        self.picking.is_some()
    }

    pub fn undoing(&self) -> bool {
        self.undoing.is_some()
    }

    pub fn start(&mut self, prw: &dyn Prw) {
        if self.picking.is_some() || self.undoing.is_some() {
            return;
        }
        self.failed = None;
        self.done = None;
        self.picking = Some(prw.auto_pick_models());
    }

    pub fn undo(&mut self, snapshot: ModelsSnapshot, prw: &dyn Prw) {
        if self.picking.is_some() || self.undoing.is_some() {
            return;
        }
        self.failed = None;
        self.undoing = Some(prw.restore_models(snapshot));
    }

    pub fn poll(&mut self) -> bool {
        let mut reread = false;
        if let Some(rx) = &self.picking {
            if let Some(result) = Reading::recv(rx, "Auto-picking models") {
                self.picking = None;
                match result {
                    Ok(done) => {
                        self.failed = None;
                        self.done = Some(done);
                        reread = true;
                    }
                    Err(why) => {
                        self.failed = Some(why);
                    }
                }
            }
        }
        if let Some(rx) = &self.undoing {
            if let Some(result) = Reading::recv(rx, "Restoring models") {
                self.undoing = None;
                match result {
                    Ok(_) => {
                        self.done = None;
                        self.failed = None;
                        reread = true;
                    }
                    Err(why) => {
                        self.failed = Some(why);
                    }
                }
            }
        }
        reread
    }

    pub fn fold(&self, signed_in: bool) -> AutoPickFold {
        AutoPickFold {
            signed_in,
            picking: self.picking(),
            undoing: self.undoing(),
            done: self.done.clone(),
            failed: self.failed.clone(),
        }
    }
}

pub struct AutoPickFold {
    signed_in: bool,
    picking: bool,
    undoing: bool,
    done: Option<AutoPickResult>,
    failed: Option<String>,
}

impl AutoPickFold {
    pub fn show(
        &self,
        ui: &mut Ui,
        title: &str,
        open: &mut bool,
        asks: &mut Vec<SettingsAsk>,
        body: impl FnOnce(&mut Ui, &mut Vec<SettingsAsk>),
    ) {
        let mut pick_clicked = false;
        widgets::setting_fold_with(
            ui,
            title,
            open,
            |ui| {
                pick_clicked = self.header_button(ui);
            },
            |ui| {
                if self.status_ui(ui, asks) {
                    ui.add_space(theme::SECTION_BREAK);
                }
                body(ui, asks);
            },
        );
        if pick_clicked {
            asks.push(SettingsAsk::AutoPickModels);
        }
        if !*open {
            self.status_ui(ui, asks);
        }
    }

    fn header_button(&self, ui: &mut Ui) -> bool {
        let t = theme::tokens(ui.ctx());
        if self.picking {
            prw_ui::widgets::pending(ui, true, |ui| {
                ui.add_enabled_ui(false, |ui| controls::box_button(ui, "Picking\u{2026}"))
                    .inner
            });
            Spin::spinner(ui, theme::SPINNER_SMALL, t.muted);
            false
        } else {
            let button = ui
                .add_enabled_ui(self.signed_in && !self.undoing, |ui| {
                    controls::box_button(ui, "Auto-pick")
                })
                .inner;
            let clicked = button.clicked();
            if !self.signed_in {
                widgets::disabled_tooltip(button, "Sign in to an AI provider first.");
            }
            clicked
        }
    }

    fn status_ui(&self, ui: &mut Ui, asks: &mut Vec<SettingsAsk>) -> bool {
        let t = theme::tokens(ui.ctx());
        let mut shown = false;
        if self.undoing {
            ui.add_space(theme::ROW_GAP);
            Settings::busy(ui, "Undoing\u{2026}");
            shown = true;
        } else if let Some(done) = &self.done {
            ui.add_space(theme::ROW_GAP);
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(&done.summary).color(t.muted));
                if controls::box_button(ui, "Undo").clicked() {
                    asks.push(SettingsAsk::UndoAutoPick(done.snapshot.clone()));
                }
            });
            shown = true;
        }
        if let Some(why) = &self.failed {
            ui.add_space(theme::ROW_GAP);
            ui.label(RichText::new(why).color(t.red));
            shown = true;
        }
        shown
    }
}
