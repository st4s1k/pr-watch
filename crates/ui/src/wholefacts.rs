use crate::parts::text_width;
use egui::{FontId, Ui};

const NO_BREAK: &str = "\u{00A0}";
const SEP: &str = " · ";

pub struct WholeFacts;

impl WholeFacts {
    pub fn of(ui: &Ui, text: &str, room: f32, font: &FontId) -> String {
        let room = room.max(0.0);
        let mut out = String::with_capacity(text.len());
        for (i, fact) in text.split(SEP).enumerate() {
            if i > 0 {
                out.push_str(NO_BREAK);
                out.push_str("· ");
            }
            let width = text_width(ui.ctx(), fact, font.clone());
            if width <= room {
                out.push_str(&fact.replace(' ', NO_BREAK));
            } else {
                out.push_str(fact);
            }
        }
        out
    }

    pub fn first_width(ui: &Ui, text: &str, font: &FontId) -> f32 {
        let first = text.split(SEP).next().unwrap_or("");
        text_width(ui.ctx(), first, font.clone())
    }
}
