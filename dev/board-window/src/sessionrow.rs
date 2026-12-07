use crate::cells::ROW_HIGH;
use crate::controls::{dot, Controls};
use crate::run::Cmd;
use crate::sessionview::Target;
use crate::theme::{regular, RED, SMALL, TEXT, TEXT3};
use crate::Board;
use eframe::egui::{
    self, containers::Sides, vec2, Align, Color32, Context, FontId, Label, Layout, RichText,
    TextStyle, Ui,
};
use prw_ui::icons::Icon;
use std::cell::RefCell;

pub enum End<'a> {
    No,
    Menu(&'a str, Cmd),
}

pub struct SessionRow<'a> {
    pub dot: Option<(Color32, bool)>,
    pub name: &'a str,
    pub owner: &'a str,
    pub state: String,
    pub more: String,
    pub red: bool,
    pub hover: String,
    pub path: &'a str,
    pub open: Option<Target>,
    pub end: End<'a>,
}

pub fn session_row(ui: &mut Ui, b: &mut Board, r: SessionRow) {
    let b = RefCell::new(b);
    let SessionRow {
        dot: mark,
        name,
        owner,
        state,
        more,
        red,
        hover,
        path,
        mut open,
        end,
    } = r;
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
                    if Controls::quiet_why(
                        ui,
                        &mut b.borrow_mut(),
                        Icon::Sessions,
                        "Session",
                        owner,
                        None,
                        vec![],
                    ) {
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
                    let wrap = !more.is_empty()
                        && width(ui.ctx(), &tail, &font) > ui.available_width() - gap;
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
            if prw_ui::controls::menu_item(ui, *way).clicked() {
                b.borrow_mut().press(*way, cmd.clone());
            }
        });
    }
}

fn width(ctx: &Context, words: &str, font: &FontId) -> f32 {
    ctx.fonts_mut(|f| {
        f.layout_no_wrap(words.into(), font.clone(), Color32::WHITE)
            .size()
            .x
    })
}

fn middle(ctx: &Context, path: &str, font: &FontId, room: f32) -> String {
    let fits = |s: &str| width(ctx, s, font) <= room;
    let parts: Vec<&str> = path.split('/').collect();
    let first = if matches!(parts[0], "~" | "") { 2 } else { 1 };
    let last = parts[parts.len() - 1];
    let mut tries = vec![path.to_string()];
    if parts.len() > first + 1 {
        tries.push(format!("{}/…/{last}", parts[..first].join("/")));
        tries.push(format!("…/{last}"));
    }
    tries
        .into_iter()
        .find(|s| !s.is_empty() && fits(s))
        .unwrap_or_default()
}

#[cfg(test)]
#[path = "tests/sessionrow.rs"]
mod tests;
