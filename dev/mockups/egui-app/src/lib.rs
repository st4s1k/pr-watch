// A runnable mockup of PR Watch's future window in egui and egui_tiles. Fake data, no network, no real logic.
// Run it: `cargo run --release` in this folder. Never shipped (topic dev/topics/ui-stack.md).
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

/// Sets the context up: the look and the SVG loader for the icons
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
    /// The whole window: the three bars, then the tiles in what is left
    pub fn show(&mut self, ui: &mut Ui) {
        self.top_bar(ui);
        self.status_bar(ui);
        self.icon_bar(ui);
        egui::CentralPanel::default()
            .frame(Frame::new().fill(theme::BG))
            .show(ui, |ui| self.tiles_ui(ui));
    }
}
