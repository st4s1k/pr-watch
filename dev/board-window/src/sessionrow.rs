// A session row of the Sessions card (the maintainer, 2026-10-30, quiz ">_ first, End last (Recommended)"): `>_`, the
// dot, the name, the state, the path, and End in the row's right-click menu. A runner's row says its source, model and
// cost in the tail (red when one is unknown) and keeps its pid, and why anything is unknown, in the hover of its name and state. Nothing leaves the card: the path is cut first (in the middle, down to nothing), then the name; the
// state and `>_` always stay.
use crate::cells::ROW_HIGH;
use crate::controls::{dot, quiet_why};
use crate::icons::Icon;
use crate::run::Cmd;
use crate::sessionview::Target;
use crate::theme::{regular, RED, SMALL, TEXT, TEXT3};
use crate::Board;
use eframe::egui::{
    self, containers::Sides, vec2, Align, Color32, Context, FontId, Label, Layout, RichText, TextStyle, Ui,
};
use std::cell::RefCell;

/// How a row ends a session: not at all (a session that only opens), or the row's right-click
/// menu that asks first (every row: the maintainer, 2026-10-30, "what if we keep only right click menu?")
pub enum End<'a> {
    No,
    Menu(&'a str, Cmd),
}

pub struct SessionRow<'a> {
    pub dot: Option<(Color32, bool)>, // the status dot before the name, filled or a ring
    pub name: &'a str,
    pub owner: &'a str, // who `>_` was pressed on, for the press's record
    pub state: String,
    pub more: String, // a faint tail after the state ("" for none): on the line when it fits, else under it
    pub red: bool, // the tail is red: something in it is unknown
    pub hover: String, // what the name and the state say when hovered ("" for nothing)
    pub path: &'a str, // the folder; "" for none
    pub open: Option<Target>, // what Session shows under the card
    pub end: End<'a>,
}

/// One session row, 22 pt high; its tail wraps under it only when it does not fit on the line
pub fn session_row(ui: &mut Ui, b: &mut Board, r: SessionRow) {
    let b = RefCell::new(b); // `>_` and End both press; the two sides draw one after the other
    let SessionRow { dot: mark, name, owner, state, more, red, hover, path, mut open, end } = r;
    let tail = format!("\u{b7} {more}");
    let tail_colour = if red { RED } else { TEXT3 };
    let tip = |label: egui::Response| {
        if !hover.is_empty() {
            label.on_hover_text(&hover);
        }
    };
    let scope = ui.scope(|ui| {
        let wrap = Sides::new()
            .height(ROW_HIGH)
            .shrink_left()
            .show(
                ui,
                |ui| {
                    let agy = open.as_ref().is_some_and(|t| t.agy).then_some("Antigravity keeps no transcript, so there are no steps to show.");
                    if quiet_why(ui, &mut b.borrow_mut(), Icon::Session, "Session", owner, agy, vec![]) {
                        if let Some(t) = open.take() {
                            b.borrow_mut().open_session("SESSIONS", t);
                        }
                    }
                    if let Some((colour, filled)) = mark {
                        dot(ui, colour, filled);
                    }
                    let font = TextStyle::Body.resolve(ui.style());
                    let gap = ui.spacing().item_spacing.x;
                    let state_w = width(ui.ctx(), &state, &font);
                    let name_room = (ui.available_width() - state_w - 2.0 * gap).max(0.0);
                    let words = RichText::new(name).color(TEXT);
                    if width(ui.ctx(), name, &font) > name_room {
                        let side = Layout::left_to_right(Align::Center);
                        ui.allocate_ui_with_layout(vec2(name_room, ROW_HIGH), side, |ui| {
                            tip(ui.add(Label::new(words).truncate()));
                        });
                    } else {
                        tip(ui.label(words));
                    }
                    tip(ui.label(RichText::new(&state).color(TEXT3)));
                    let wrap = !more.is_empty() && width(ui.ctx(), &tail, &font) > ui.available_width() - gap;
                    if !more.is_empty() && !wrap {
                        ui.label(RichText::new(&tail).color(tail_colour));
                    }
                    let room = ui.available_width() - gap;
                    let shown = middle(ui.ctx(), path, &font, room);
                    if !shown.is_empty() {
                        let label = ui.label(RichText::new(&shown).color(TEXT3));
                        if shown != path {
                            label.on_hover_text(path);
                        }
                    }
                    wrap
                },
                |_| {},
            )
            .0;
        if wrap {
            ui.horizontal(|ui| {
                ui.add_space(18.0);
                ui.label(RichText::new(&more).font(regular(SMALL)).color(tail_colour));
            });
        }
    });
    if let End::Menu(way, cmd) = &end {
        scope.response.container_context_menu(|ui| {
            if ui.button(*way).clicked() {
                b.borrow_mut().press(*way, cmd.clone());
            }
        });
    }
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
