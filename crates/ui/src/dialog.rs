use crate::parts::drawn_height;
use crate::theme;
use egui::{Context, Id, Modal, ModalResponse, ScrollArea, Ui, Vec2};

pub struct Dialog;

#[derive(Clone, Copy)]
struct DrawnList {
    pass: u64,
    height: f32,
}

impl Dialog {
    pub fn modal(ctx: &Context, id: Id) -> Modal {
        Modal::new(id).frame(theme::dialog_frame(&ctx.global_style()))
    }

    pub fn sized<T>(
        ctx: &Context,
        id: Id,
        outer: Vec2,
        content: impl FnOnce(&mut Ui) -> T,
    ) -> ModalResponse<T> {
        let inner = outer
            - theme::dialog_frame(&ctx.global_style())
                .total_margin()
                .sum();
        Self::modal(ctx, id).show(ctx, |ui| {
            ui.set_width(inner.x);
            ui.set_height(inner.y);
            content(ui)
        })
    }

    pub fn room(ctx: &Context) -> Vec2 {
        let edge = theme::MODAL_EDGE + f32::from(theme::DIALOG_PAD);
        ctx.content_rect().size() - Vec2::splat(edge + edge)
    }

    pub fn max_width(ui: &Ui, want: f32) -> f32 {
        want.min(Self::room(ui.ctx()).x.max(theme::MIN_DIALOG_WIDTH))
    }

    pub fn list<T>(ui: &mut Ui, area: ScrollArea, most: f32, rows: impl FnOnce(&mut Ui) -> T) -> T {
        Self::list_viewport(ui, area, most, |ui, _| rows(ui))
    }

    pub fn list_viewport<T>(
        ui: &mut Ui,
        area: ScrollArea,
        most: f32,
        rows: impl FnOnce(&mut Ui, egui::Rect) -> T,
    ) -> T {
        let id = ui.layer_id().id.with("dialog-list");
        let last = DrawnList::last(ui.ctx(), id);
        let room = last.map_or(f32::INFINITY, |last| last.room(ui));
        let high = most.min(room).max(theme::ROW);
        let shown = area
            .max_height(high)
            .min_scrolled_height(high)
            .show_viewport(ui, rows);
        let drawn = DrawnList {
            pass: ui.ctx().cumulative_pass_nr(),
            height: drawn_height(&shown),
        };
        ui.data_mut(|data| data.insert_temp(id, drawn));
        if !last.is_some_and(|last| last.is_as_high_as(drawn)) {
            ui.ctx()
                .request_discard("a dialog is placed by the size it had before its list changed");
            ui.ctx().request_repaint();
        }
        shown.inner
    }
}

impl DrawnList {
    fn last(ctx: &Context, id: Id) -> Option<Self> {
        ctx.data(|data| data.get_temp::<DrawnList>(id))
            .filter(|drawn| drawn.pass + 1 == ctx.cumulative_pass_nr())
    }

    fn is_as_high_as(self, other: Self) -> bool {
        (self.height - other.height).abs() < f32::EPSILON
    }

    fn room(self, ui: &Ui) -> f32 {
        let outer = ui.ctx().memory(|memory| memory.area_rect(ui.layer_id().id));
        outer.map_or(f32::INFINITY, |outer| {
            let around = outer.height() - self.height;
            ui.ctx().content_rect().height() - 2.0 * theme::MODAL_EDGE - around
        })
    }
}
