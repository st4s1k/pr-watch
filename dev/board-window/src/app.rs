// The board as an eframe app: the left column's width is the one thing kept between runs.
use crate::{columns, Board};
use eframe::egui::Ui;

/// The key the left column's width is kept under
const LEFT_KEY: &str = "left column";

impl Board {
    /// What the last run kept: the left column's width
    pub fn restore(&mut self, s: &dyn eframe::Storage) {
        self.left = s
            .get_string(LEFT_KEY)
            .and_then(|w| w.parse().ok())
            .unwrap_or(columns::LEFT);
    }
}

impl eframe::App for Board {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.ui(ui);
    }

    fn save(&mut self, s: &mut dyn eframe::Storage) {
        s.set_string(LEFT_KEY, self.left.to_string());
    }

    fn persist_egui_memory(&self) -> bool {
        false // only the width is kept, nothing else changes
    }
}
