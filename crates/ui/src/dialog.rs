use crate::theme;
use egui::{Context, Id, Modal, ModalResponse, Ui, Vec2};

pub struct Dialog;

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
}
