use crate::reader::items::Priority;
use crate::rowmenu::PRIORITY;
use crate::tables::{Row, Table};
use crate::Board;
use eframe::egui::{Response, Sense, Stroke};
use egui_extras::TableBuilder;
use prw_ui::theme;

#[derive(Clone)]
struct Dragged {
    table: String,
    name: String,
    level: Priority,
}

pub struct DragRow;

impl DragRow {
    fn moves(b: &Board, t: &Table) -> bool {
        t.menu.iter().any(|(_, w)| *w == PRIORITY) && !b.sorts.contains_key(t.key)
    }

    pub fn sensed<'a>(builder: TableBuilder<'a>, b: &Board, t: &Table) -> TableBuilder<'a> {
        if Self::moves(b, t) {
            builder.sense(Sense::click_and_drag())
        } else {
            builder
        }
    }

    pub fn run(res: &Response, b: &mut Board, t: &Table, rows: &[Row], at: usize) {
        if !Self::moves(b, t) {
            return;
        }
        let here = &rows[at];
        res.dnd_set_drag_payload(Dragged {
            table: t.key.to_string(),
            name: here.name.clone(),
            level: here.priority,
        });
        let fits =
            |d: &Dragged| d.table == t.key && d.name != here.name && d.level == here.priority;
        let from = |d: &Dragged| rows.iter().position(|r| r.name == d.name);
        if let Some(d) = res.dnd_hover_payload::<Dragged>().filter(|d| fits(d)) {
            if let Some(from) = from(&d) {
                let edge = if from < at {
                    res.rect.bottom()
                } else {
                    res.rect.top()
                };
                let t = theme::tokens(&res.ctx);
                res.ctx.layer_painter(res.layer_id).hline(
                    res.rect.x_range(),
                    edge,
                    Stroke::new(2.0, t.blue),
                );
            }
        }
        let Some(d) = res.dnd_release_payload::<Dragged>().filter(|d| fits(d)) else {
            return;
        };
        let Some(from) = from(&d) else { return };
        let side = if from < at { "after" } else { "before" };
        let cmd = (t.act)(&format!("Move {side} {}", here.name), &rows[from]);
        b.press(format!("Move {}", rows[from].title), cmd);
    }
}
