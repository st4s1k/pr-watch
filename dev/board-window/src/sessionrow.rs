// A session row of the Sessions card (the maintainer, 2026-10-30, quiz ">_ first, End last (Recommended)"): `>_`, the
// dot, the name, the state, the path, and End at the row's right end. Nothing leaves the card: the path is cut first
// (in the middle, down to nothing), then the name; the state, `>_` and End always stay.
use crate::cells::ROW_HIGH;
use crate::controls::{dot, end_button, quiet};
use crate::icons::Icon;
use crate::run::Cmd;
use crate::theme::{TEXT, TEXT3};
use crate::Board;
use eframe::egui::{
    containers::Sides, vec2, Color32, Context, FontId, Label, Layout, RichText, TextStyle, Ui,
};
use std::cell::RefCell;

pub struct SessionRow<'a> {
    pub dot: Option<(Color32, bool)>, // the status dot before the name, filled or a ring
    pub name: &'a str,
    pub owner: &'a str, // who `>_` was pressed on, for the press's record
    pub state: String,
    pub path: &'a str, // the folder; "" for none
    pub open: Cmd,
    pub end: Option<(&'a str, Cmd)>, // End's ask and command; None for a session that only opens
}

/// One session row, 22 pt high
pub fn session_row(ui: &mut Ui, b: &mut Board, r: SessionRow) {
    let b = RefCell::new(b); // `>_` and End both press; the two sides draw one after the other
    let SessionRow { dot: mark, name, owner, state, path, open, end } = r;
    Sides::new().height(ROW_HIGH).shrink_left().show(
        ui,
        |ui| {
            quiet(ui, &mut b.borrow_mut(), Icon::Session, "Session", owner, true, open);
            if let Some((colour, filled)) = mark {
                dot(ui, colour, filled);
            }
            let font = TextStyle::Body.resolve(ui.style());
            let gap = ui.spacing().item_spacing.x;
            let state_w = width(ui.ctx(), &state, &font);
            let name_room = (ui.available_width() - state_w - 2.0 * gap).max(0.0);
            let words = RichText::new(name).color(TEXT);
            if width(ui.ctx(), name, &font) > name_room {
                let side = Layout::left_to_right(eframe::egui::Align::Center);
                ui.allocate_ui_with_layout(vec2(name_room, ROW_HIGH), side, |ui| {
                    ui.add(Label::new(words).truncate());
                });
            } else {
                ui.label(words);
            }
            ui.label(RichText::new(&state).color(TEXT3));
            let room = ui.available_width() - gap;
            let shown = middle(ui.ctx(), path, &font, room);
            if !shown.is_empty() {
                let label = ui.label(RichText::new(&shown).color(TEXT3));
                if shown != path {
                    label.on_hover_text(path);
                }
            }
        },
        |ui| {
            if let Some((way, cmd)) = end {
                end_button(ui, &mut b.borrow_mut(), way, cmd);
            }
        },
    );
}

fn width(ctx: &Context, words: &str, font: &FontId) -> f32 {
    ctx.fonts_mut(|f| f.layout_no_wrap(words.into(), font.clone(), Color32::WHITE).size().x)
}

/// The path cut to fit `room`: the whole path, else its first folder, "…" and its last ("~/.pr-watch/…/web-API-5127"),
/// else "…" and its last, else nothing
fn middle(ctx: &Context, path: &str, font: &FontId, room: f32) -> String {
    let fits = |s: &str| width(ctx, s, font) <= room;
    let parts: Vec<&str> = path.split('/').collect();
    let first = if matches!(parts[0], "~" | "") { 2 } else { 1 }; // "~/.pr-watch", "/Users"
    let last = parts[parts.len() - 1];
    let mut tries = vec![path.to_string()];
    if parts.len() > first + 1 {
        tries.push(format!("{}/…/{last}", parts[..first].join("/")));
        tries.push(format!("…/{last}"));
    }
    tries.into_iter().find(|s| !s.is_empty() && fits(s)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn middle_gives_the_whole_path_when_it_fits_then_first_and_last_then_nothing() {
        let path = "~/.pr-watch/checkouts/.dev/web-API-5127";
        let ctx = Context::default();
        ctx.run_pass(Default::default(), |ctx| {
            let font = FontId::proportional(14.0);
            let w = |s: &str| width(ctx, s, &font);
            assert_eq!(middle(ctx, path, &font, w(path)), path);
            assert_eq!(middle(ctx, path, &font, w(path) - 1.0), "~/.pr-watch/…/web-API-5127");
            assert_eq!(middle(ctx, path, &font, w("…/web-API-5127")), "…/web-API-5127");
            assert_eq!(middle(ctx, path, &font, 1.0), "");
            assert_eq!(middle(ctx, "", &font, 100.0), "");
        })
        .drop_without_applying_deltas();
    }
}
