// The board's top, in one column at every width: Usage first, then Runners, the builds' callout and Jobs (the maintainer,
// 2026-11-08: "I hate the vertical split in two columns, both barely fit, move the usage on top"). Notifications and
// Errors leave it: quiz "Rest below, width cap" (2026-10-29).
use crate::{cards, runners, usage, Board};
use eframe::egui::Ui;

fn runners(ui: &mut Ui, b: &mut Board) {
    runners::runners(ui, b);
    runners::band(ui, b);
    crate::jobs::card(ui, b);
}

pub fn top(ui: &mut Ui, b: &mut Board) {
    usage::usage(ui, b);
    cards::line(ui);
    runners(ui, b);
}
