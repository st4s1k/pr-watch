use crate::controls::Controls;
use crate::pausewhy;
use crate::queue::priority::Setter;
use crate::reader::items::Priority;
use crate::rowslot::Faces;
use crate::run::Cmd;
use crate::tables::{PauseMark, Row, RowCut, Table};
use crate::tips::Tips;
use crate::Board;
use eframe::egui::{self, vec2, Rect, Response, Ui};
use prw_ui::icons::Icon;
use prw_ui::splitrow::SplitRow;
use prw_ui::theme::{self, ICON_BOX};

pub const TIP: &str = "Right-click: Park, Priority, Pause here";
pub const PRIORITY: &str = "Priority";
pub const STOPS: &str = "Builds stop before this item";

type Act<'a> = dyn Fn(&str, &Row) -> Cmd + 'a;

pub struct RowMenu;

impl RowMenu {
    fn taken_id() -> egui::Id {
        egui::Id::unique("board-window-row-tip-taken")
    }

    fn inside_id() -> egui::Id {
        egui::Id::unique("board-window-row-tip-inside")
    }

    pub fn new_row(ctx: &egui::Context) {
        if !ctx
            .data(|d| d.get_temp::<bool>(Self::inside_id()))
            .unwrap_or(false)
        {
            ctx.data_mut(|d| d.insert_temp(Self::taken_id(), false));
        }
    }

    pub fn inside<R>(ctx: &egui::Context, draw: impl FnOnce() -> R) -> R {
        ctx.data_mut(|d| d.insert_temp(Self::inside_id(), true));
        let out = draw();
        ctx.data_mut(|d| d.insert_temp(Self::inside_id(), false));
        out
    }

    pub fn own_tip(part: &Response) {
        if part.hovered() {
            part.ctx.data_mut(|d| d.insert_temp(Self::taken_id(), true));
        }
    }

    fn offers(act: &Act, words: &str, r: &Row) -> bool {
        let words = if words == PRIORITY {
            Priority::High.label()
        } else {
            words
        };
        !act(words, r).is_empty()
    }

    pub fn has_action(list: &[(Icon, &str)], act: &Act, r: &Row) -> bool {
        !r.building && r.cut.is_none() && list.iter().any(|(_, w)| Self::offers(act, w, r))
    }

    fn word_button(ui: &mut Ui, words: &str, colour: egui::Color32) -> bool {
        let res = prw_ui::controls::word_button(ui, words, colour);
        Self::own_tip(&res);
        res.clicked()
    }

    pub fn cut_w(ui: &Ui, discuss: f32) -> f32 {
        let word = |words| SplitRow::button_w(ui, words, false);
        let pick = SplitRow::sum_w(ui, &[word("Delete"), word("Keep"), word("Later"), discuss]);
        let ask = SplitRow::sum_w(
            ui,
            &[
                SplitRow::label_w(ui, "Delete this cut?"),
                word("Delete for good"),
                word("Cancel"),
            ],
        );
        pick.max(ask)
    }

    pub fn cut_actions(ui: &mut Ui, b: &mut Board, r: &Row, cut: &RowCut) {
        let t = theme::tokens(ui.ctx());
        if b.confirm_cut.as_deref() == Some(cut.id.as_str()) {
            ui.label(eframe::egui::RichText::new("Delete this cut?").color(t.muted));
            if Self::word_button(ui, "Delete for good", t.red) {
                b.confirm_cut = None;
                b.settle_cut(
                    &format!("Delete {}", r.title),
                    &cut.lane,
                    &r.title,
                    &cut.id,
                    "delete",
                    "",
                );
            }
            if Self::word_button(ui, "Cancel", t.muted) {
                b.confirm_cut = None;
            }
            return;
        }
        if Self::word_button(ui, "Delete", t.red) {
            b.confirm_cut = Some(cut.id.clone());
        }
        if Self::word_button(ui, "Keep", t.blue) {
            b.confirm_cut = None;
            b.settle_cut(
                &format!("Keep {}", r.title),
                &cut.lane,
                &r.title,
                &cut.id,
                "keep",
                "",
            );
        }
        if Self::word_button(ui, "Later", t.blue) {
            b.confirm_cut = None;
            b.settle_cut(
                &format!("Later {}", r.title),
                &cut.lane,
                &r.title,
                &cut.id,
                "later",
                &cut.lost,
            );
        }
    }

    pub fn discuss_actions(ui: &mut Ui, b: &mut Board, r: &Row, faces: Faces) {
        if let Some(discuss) = &r.discuss {
            crate::discuss::Discuss::buttons(ui, b, discuss, r.picture_url.as_deref(), faces);
        }
    }

    pub fn actions_w(ui: &Ui, t: &Table, r: &Row, faces: Faces) -> f32 {
        if !Self::has_action(t.actions, t.act, r) {
            return 0.0;
        }
        let widths: Vec<f32> = t
            .actions
            .iter()
            .filter(|(_, words)| Self::offers(t.act, words, r))
            .map(|(_, words)| faces.button_w(ui, words))
            .collect();
        SplitRow::sum_w(ui, &widths)
    }

    pub fn slot_actions(ui: &mut Ui, b: &mut Board, t: &Table, r: &Row, faces: Faces) {
        for &(icon, words) in t.actions.iter().filter(|(_, w)| Self::offers(t.act, w, r)) {
            Controls::slot_action(ui, b, faces, icon, words, &r.title, (t.act)(words, r));
        }
    }

    fn menu_actions(ui: &mut Ui, b: &mut Board, list: &[(Icon, &str)], act: &Act, r: &Row) {
        for &(icon, orig) in list.iter().filter(|(_, w)| Self::offers(act, w, r)) {
            if orig == PRIORITY {
                Self::priority_menu(ui, b, icon, act, r);
                continue;
            }
            let (icon, words) = match orig {
                "Pause here" if r.pause == PauseMark::Yours => (Icon::Cross, "Unpause"),
                _ => (icon, orig),
            };
            if words == "Pause here" {
                if Controls::row_action(ui, b, icon, words, &r.title, vec![]) {
                    pausewhy::ask(
                        ui.ctx(),
                        pausewhy::Ask::new(
                            "Why pause here?",
                            format!("{words} {}", r.title).trim(),
                            act(orig, r),
                        ),
                    );
                }
            } else {
                Controls::row_action(ui, b, icon, words, &r.title, act(orig, r));
            }
        }
    }

    fn priority_menu(ui: &mut Ui, b: &mut Board, icon: Icon, act: &Act, r: &Row) {
        let t = theme::tokens(ui.ctx());
        ui.menu_button((icon.image(ICON_BOX).tint(t.muted), PRIORITY), |ui| {
            for level in Priority::ALL {
                let mark = if level == r.priority {
                    Icon::Fine
                } else {
                    Icon::Pending
                };
                let words = level.label();
                Controls::row_action(ui, b, mark, words, &r.title, act(words, r));
            }
            ui.separator();
            let words = "Let groom decide";
            let why = if r.priority == Priority::Urgent {
                Some(Tips::tip(words, "urgent"))
            } else if !Setter::holds(r.priority_by.as_deref()) {
                Some(Tips::tip(words, "groom"))
            } else {
                None
            };
            Controls::row_action_why(ui, b, Icon::Refresh, words, &r.title, why, act(words, r));
        });
    }

    pub fn menu(res: &Response, b: &mut Board, t: &Table, r: &Row) {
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
                Self::menu_actions(ui, b, &list, t.act, r);
            } else {
                ui.close();
            }
        });
    }

    pub fn tint(ui: &Ui, r: &Row, first: bool) {
        let t = theme::tokens(ui.ctx());
        if r.priority.goes_first() {
            prw_ui::tables::TableParts::row_tint(ui, t.violet.gamma_multiply(0.10));
            if first {
                let strip = prw_ui::tables::TableParts::row_bar(ui, t.violet);
                if let Some(by) = &r.lifter {
                    Self::why_lifted(ui, strip, r.priority, &by.title);
                }
            }
        }
        if r.pause != PauseMark::None {
            prw_ui::tables::TableParts::row_tint(ui, t.amber.gamma_multiply(0.12));
        }
    }

    fn why_lifted(ui: &Ui, strip: Rect, level: Priority, by: &str) {
        let hover = format!("{} because {by} needs it", level.word());
        let place = Rect::from_min_size(strip.min, vec2(8.0, strip.height()));
        let mark = ui
            .interact(
                place,
                ui.scope_id().with("priority-why"),
                egui::Sense::hover(),
            )
            .on_hover_text(&hover);
        mark.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Image, true, &hover));
        Self::own_tip(&mark);
    }
}
