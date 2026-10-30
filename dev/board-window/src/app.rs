// The board as an eframe app: what the window keeps between runs is kept.rs's.
use crate::{kept, Board};
use eframe::egui::Ui;

impl Board {
    /// What the last run kept
    pub fn restore(&mut self, s: &dyn eframe::Storage) {
        kept::restore(self, s);
    }
}

impl eframe::App for Board {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.ui(ui);
    }

    fn save(&mut self, s: &mut dyn eframe::Storage) {
        kept::save(self, s);
    }

    fn persist_egui_memory(&self) -> bool {
        false // only what kept.rs names is kept, nothing else changes
    }
}
