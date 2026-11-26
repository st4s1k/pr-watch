pub mod app;
pub mod bars;
pub mod bottom;
pub mod data;
pub mod detail;
pub mod fonts;
pub mod icons;
pub mod list;
pub mod sidebar;
pub mod state;
pub mod theme;
pub mod widgets;

use eframe::egui::{self, Frame, Ui};

pub fn setup(ctx: &egui::Context) {
    theme::install(ctx);
    egui_extras::install_image_loaders(ctx);
}

impl eframe::App for app::App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }

    fn on_exit(&mut self) {
        self.save_layout();
    }
}

impl app::App {
    pub fn show(&mut self, ui: &mut Ui) {
        self.top_bar(ui);
        self.status_bar(ui);
        self.icon_bar(ui);
        egui::CentralPanel::default()
            .frame(Frame::new().fill(theme::BG))
            .show(ui, |ui| self.tiles_ui(ui));
    }
}
