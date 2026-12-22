use crate::theme;
use egui::{RichText, Ui};

pub struct FactDot;

impl FactDot {
    pub fn show(ui: &mut Ui) {
        let faint = theme::tokens(ui.ctx()).faint;
        ui.label(RichText::new("\u{b7}").color(faint));
    }
}
