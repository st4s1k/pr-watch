// A queue row's Park, VIP and Pause here are its right-click menu, not buttons (the maintainer, 2026-10-30: "what if
// we keep only right click menu?"); the paused row is amber with a pause mark. A table's hovered row still shows its
// own buttons (Unpark, Clear) by `actions`.
use crate::controls::Controls;
use crate::icons::Icon;
use crate::run::Cmd;
use crate::tables::{PauseMark, Row, Table};
use crate::theme::{AMBER, VIOLET};
use crate::Board;
use eframe::egui::{self, vec2, Rect, Response, Ui};

pub const TIP: &str = "Right-click: Park, VIP, Pause here";
pub const STOPS: &str = "Builds stop before this item";

type Act<'a> = dyn Fn(&str, &Row) -> Cmd + 'a;

/// A queue row's right-click menu, its tint and its own tip
pub struct RowMenu;

impl RowMenu {
    /// One hover text at a time on a row (the maintainer, 2026-10-31: "there are two conflicting tooltips in queues"): the
    /// row's tip shows only where nothing under the pointer has a text of its own. A part that has one says so here, while
    /// its row is drawn; `menu` reads it after the row's cells
    fn taken_id() -> egui::Id {
        egui::Id::unique("board-window-row-tip-taken")
    }

    fn inside_id() -> egui::Id {
        egui::Id::unique("board-window-row-tip-inside")
    }

    /// A new row begins: nothing on it has a text yet. A row of a table drawn inside an open row (`inside`) is no new row: its
    /// texts count for the open row
    pub fn new_row(ctx: &egui::Context) {
        if !ctx
            .data(|d| d.get_temp::<bool>(Self::inside_id()))
            .unwrap_or(false)
        {
            ctx.data_mut(|d| d.insert_temp(Self::taken_id(), false));
        }
    }

    /// Runs `draw`, a table inside the open row being drawn: its rows keep the open row's count of texts
    pub fn inside<R>(ctx: &egui::Context, draw: impl FnOnce() -> R) -> R {
        ctx.data_mut(|d| d.insert_temp(Self::inside_id(), true));
        let out = draw();
        ctx.data_mut(|d| d.insert_temp(Self::inside_id(), false));
        out
    }

    /// `part` has a hover text of its own, or is a control: the row's tip stays away while the pointer is on it
    pub fn own_tip(part: &Response) {
        if part.hovered() {
            part.ctx.data_mut(|d| d.insert_temp(Self::taken_id(), true));
        }
    }

    /// Whether a row has an action to show: not the row being built, and one with a command
    pub fn has_action(list: &[(Icon, &str)], act: &Act, r: &Row) -> bool {
        !r.building && list.iter().any(|(_, w)| !act(w, r).is_empty())
    }

    /// A row's actions; a VIP row's VIP takes it back (a lifted row's takes back the mark that lifts it, and names it), in the terminal board's word (the maintainer, 2026-10-27;
    /// 2026-10-29: "VIP item has a VIP button?"), and the paused row's Pause here takes the pause away (Unpause)
    pub fn actions(ui: &mut Ui, b: &mut Board, list: &[(Icon, &str)], act: &Act, r: &Row) {
        for &(icon, orig) in list.iter().filter(|(_, w)| !act(w, r).is_empty()) {
            let (icon, words) = match (orig, &r.lifter) {
                ("VIP", Some(by)) if r.vip => (Icon::Unvip, format!("un-VIP {}", by.title)),
                ("VIP", None) if r.vip => (Icon::Unvip, "un-VIP".to_string()),
                ("Pause here", _) if r.pause == PauseMark::Yours => {
                    (Icon::Close, "Unpause".to_string())
                }
                _ => (icon, orig.to_string()),
            };
            Controls::row_action(ui, b, icon, &words, &r.title, act(orig, r));
        }
    }

    /// The right-click menu of a row: its table's `menu` entries; the row being built has none, but for the Unpause
    /// of your pause on it. The menu is of the item that was right-clicked: if a read moves another item into its place,
    /// it closes
    pub fn menu(res: Response, b: &mut Board, t: &Table, r: &Row) {
        let own = r.building && r.pause == PauseMark::Yours;
        if t.menu.is_empty() || !(own || Self::has_action(t.menu, t.act, r)) {
            return;
        }
        let id = egui::Id::unique(("board-window-row-menu", t.key));
        if res.secondary_clicked() {
            res.ctx.data_mut(|d| d.insert_temp(id, r.title.clone()));
        }
        let list: Vec<(Icon, &str)> = t
            .menu
            .iter()
            .filter(|(_, w)| !r.building || *w == "Pause here")
            .copied()
            .collect();
        let taken = res
            .ctx
            .data(|d| d.get_temp::<bool>(Self::taken_id()))
            .unwrap_or(false);
        let res = if taken || res.context_menu_opened() {
            res.clone()
        } else {
            res.clone().on_hover_text(TIP)
        };
        res.context_menu(|ui| {
            if res
                .ctx
                .data(|d| d.get_temp::<String>(id))
                .is_some_and(|title| title == r.title)
            {
                Self::actions(ui, b, &list, t.act, r);
            } else {
                ui.close();
            }
        });
    }

    /// A row's tints over its cell, wider by half the gap to its neighbours so the cells meet in one strip.
    /// The paused row is amber. A VIP row is faint violet, with a 2 pt violet bar at the left of its first cell.
    pub fn tint(ui: &Ui, r: &Row, first: bool) {
        if r.vip {
            prw_ui::tables::TableParts::row_tint(ui, VIOLET.gamma_multiply(0.10));
            if first {
                let strip = prw_ui::tables::TableParts::row_bar(ui, VIOLET);
                if let Some(by) = &r.lifter {
                    Self::why_vip(ui, strip, &by.title);
                }
            }
        }
        if r.pause != PauseMark::None {
            prw_ui::tables::TableParts::row_tint(ui, AMBER.gamma_multiply(0.12));
        }
    }

    /// The hover of a lifted row's violet bar: which marked item needs it. The bar stays as it is drawn; only its place answers
    fn why_vip(ui: &Ui, strip: Rect, marked: &str) {
        let hover = format!("VIP because {marked} needs it");
        let place = Rect::from_min_size(strip.min, vec2(8.0, strip.height()));
        let mark = ui
            .interact(place, ui.scope_id().with("vip-why"), egui::Sense::hover())
            .on_hover_text(&hover);
        mark.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Image, true, &hover));
        Self::own_tip(&mark);
    }
}
