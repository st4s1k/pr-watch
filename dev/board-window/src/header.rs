// The header bar: the board's name and what it shows, and at the right that it is live, with Restart to update
// beside it when main has newer program code (restart.rs). Words as the terminal board's (Header.tsx).
use crate::controls::dot;
use crate::loadmeter;
use crate::read::text;
use crate::restart;
use crate::theme::{regular, semibold, BODY, GREEN, RED, SMALL, TEXT, TEXT2, TEXT3, TITLE};
use crate::Board;
use eframe::egui::{Align, Label, Layout, RichText, Ui};

/// The header bar: the board's name and what it shows, and at the right that it is live
pub fn header(ui: &mut Ui, b: &mut Board) {
    ui.horizontal(|ui| {
        ui.add_space(4.0);
        ui.label(
            RichText::new("pr-watch dev")
                .font(semibold(TITLE))
                .color(TEXT),
        );
        ui.add(Label::new(RichText::new("What the development flow runs").color(TEXT3)).truncate());
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add_space(4.0);
            ui.label(RichText::new("follows changes").font(regular(SMALL)).color(TEXT3));
            ui.label(
                RichText::new(text(&b.read, "now"))
                    .font(semibold(BODY))
                    .color(TEXT2),
            );
            // a failed read keeps the last board and says so, with the time of the read it shows (honest state)
            let (words, colour) = if b.read_failed {
                ("Read failed", RED)
            } else if b.read.is_null() {
                ("Reading", TEXT3)
            } else {
                ("Live", GREEN)
            };
            ui.label(RichText::new(words).color(colour));
            dot(ui, colour, true);
            restart::button(ui, b); // left of Live
            loadmeter::show(ui); // and left of that: the Mac's load
        });
    });
}
