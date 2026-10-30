// A queue row's Park, VIP and Pause here are its right-click menu, not buttons (the maintainer, 2026-10-30: "what if
// we keep only right click menu?"); the paused row is amber with a pause mark. A table's hovered row still shows its
// own buttons (Unpark, Clear) by `actions`.
use crate::controls::row_action;
use crate::icons::Icon;
use crate::run::Cmd;
use crate::tables::{PauseMark, Row, Table};
use crate::theme::AMBER;
use crate::Board;
use eframe::egui::{self, Response, Ui};

pub const TIP: &str = "Right-click: Park, VIP, Pause here";
pub const STOPS: &str = "Builds stop before this item";

type Act<'a> = dyn Fn(&str, &Row) -> Cmd + 'a;

/// Whether a row has an action to show: not the row being built, and one with a command
pub fn has_action(list: &[(Icon, &str)], act: &Act, r: &Row) -> bool {
    !r.building && list.iter().any(|(_, w)| !act(w, r).is_empty())
}

/// A row's actions; a VIP row's VIP takes it back, in the terminal board's word (the maintainer, 2026-10-27;
/// 2026-10-29: "VIP item has a VIP button?"), and the paused row's Pause here takes the pause away
pub fn actions(ui: &mut Ui, b: &mut Board, list: &[(Icon, &str)], act: &Act, r: &Row) {
    for &(icon, orig) in list.iter().filter(|(_, w)| !act(w, r).is_empty()) {
        let (icon, words) = match orig {
            "VIP" if r.vip => (Icon::Unvip, "un-VIP"),
            "Pause here" if r.pause == PauseMark::Yours => (Icon::Close, "Remove pause"),
            _ => (icon, orig),
        };
        row_action(ui, b, icon, words, &r.title, act(orig, r));
    }
}

/// The right-click menu of a row: its table's `menu` entries; the row being built has none, but for the Remove pause
/// of your pause on it. The menu is of the item that was right-clicked: if a read moves another item into its place,
/// it closes
pub fn menu(res: Response, b: &mut Board, t: &Table, r: &Row) {
    let own = r.building && r.pause == PauseMark::Yours;
    if t.menu.is_empty() || !(own || has_action(t.menu, t.act, r)) {
        return;
    }
    let id = egui::Id::unique(("board-window-row-menu", t.key));
    if res.secondary_clicked() {
        res.ctx.data_mut(|d| d.insert_temp(id, r.title.clone()));
    }
    let list: Vec<(Icon, &str)> = t.menu.iter().filter(|(_, w)| !r.building || *w == "Pause here").copied().collect();
    res.clone().on_hover_text(TIP).context_menu(|ui| {
        if res.ctx.data(|d| d.get_temp::<String>(id)).is_some_and(|title| title == r.title) {
            actions(ui, b, &list, t.act, r);
        } else {
            ui.close();
        }
    });
}

/// The paused row's amber tint over its cell, wider by half the gap to its neighbours so the cells meet in one strip
pub fn tint(ui: &Ui, r: &Row) {
    if r.pause == PauseMark::None {
        return;
    }
    let half = egui::vec2(ui.spacing().item_spacing.x / 2.0, 0.0);
    let mut p = ui.painter().clone();
    p.set_clip_rect(ui.clip_rect().expand2(half)); // a cell's clip would cut the half-gap it paints
    p.rect_filled(ui.max_rect().expand2(half), 0.0, AMBER.gamma_multiply(0.12));
}
