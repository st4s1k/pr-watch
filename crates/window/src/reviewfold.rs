use eframe::egui::{RichText, Ui};
pub use prw_answers::mineparts::{
    FactLine, FixedFile, FixedHead, FixedItem, ReviewFact, ReviewFactPiece, ReviewFacts,
    ReviewFixed, ReviewSettled, SettledSection,
};
use prw_ui::theme;

pub struct ReviewFold;

impl ReviewFold {
    pub fn facts_line(ui: &mut Ui, facts: &ReviewFacts) {
        let line = &facts.mac;
        if line.mode == "none" || line.facts.is_empty() {
            return;
        }
        let t = theme::tokens(ui.ctx());
        ui.add_space(theme::TIGHT_GAP);
        ui.horizontal_wrapped(|ui| {
            for piece in line.facts.iter().flat_map(|fact| &fact.pieces) {
                let text = RichText::new(&piece.text).color(t.muted);
                ui.label(if piece.b {
                    text.font(theme::semibold(theme::BODY))
                } else {
                    text
                });
            }
        });
    }

    pub fn fixed(ui: &mut Ui, fixed: &ReviewFixed) {
        let t = theme::tokens(ui.ctx());
        ui.add_space(theme::ROW_GAP);
        ui.label(
            RichText::new(&fixed.summary)
                .font(theme::semibold(theme::BODY))
                .color(t.text),
        );
        for file in &fixed.files {
            let place = if file.head.name.is_empty() {
                &file.head.text
            } else {
                &file.head.name
            };
            for item in &file.items {
                ui.add_space(theme::TIGHT_GAP);
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(place).color(t.muted));
                    if !item.line.is_empty() {
                        ui.label(RichText::new(format!(":{}", item.line)).color(t.muted));
                    }
                    ui.label(RichText::new(&item.problem).color(t.text));
                });
            }
        }
    }
}
