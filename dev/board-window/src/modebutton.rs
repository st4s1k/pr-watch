use crate::widths::Widths;
use eframe::egui::{Color32, RichText, Ui};
use prw_ui::theme::{self, regular, semibold, Palette, Tone, BODY};

pub struct ModeButton;

impl ModeButton {
    pub fn label(away: bool) -> &'static str {
        if away {
            "away"
        } else {
            "normal"
        }
    }

    pub fn tooltip(away: bool) -> &'static str {
        if away {
            "Dev chat mode: away (decides reversible choices alone, no quiz, no phone push). Click to switch to normal."
        } else {
            "Dev chat mode: normal (asks before decisions and sends notifications). Click to switch to away."
        }
    }

    pub fn colour(away: bool, t: &Palette, on_chrome: bool) -> Color32 {
        if away {
            if on_chrome {
                t.on_chrome_tone(Tone::Amber)
            } else {
                t.amber
            }
        } else if on_chrome {
            t.on_chrome_muted
        } else {
            t.muted
        }
    }

    pub fn width(ui: &Ui, b: &crate::Board) -> f32 {
        let font = if b.snap.away {
            semibold(BODY)
        } else {
            regular(BODY)
        };
        Widths::text(ui.ctx(), Self::label(b.snap.away), font) + 2.0 * ui.spacing().button_padding.x
    }

    pub fn show(ui: &mut Ui, b: &mut crate::Board, on_chrome: bool) {
        let t = theme::tokens(ui.ctx());
        let away = b.snap.away;
        let font = if away { semibold(BODY) } else { regular(BODY) };
        let text = RichText::new(Self::label(away))
            .font(font)
            .color(Self::colour(away, t, on_chrome));
        let response = ui
            .add(prw_ui::controls::button(text).frame_when_inactive(false))
            .on_hover_text(Self::tooltip(away));
        if response.clicked() {
            b.toggle_away(ui.ctx());
        }
    }
}
