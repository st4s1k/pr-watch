use crate::look::Look;
use crate::pane::Pane;
use eframe::egui::{Context, Id, Key, Modal, Modifiers, Vec2};
use prw_ui::theme;

pub struct ModalHost;

impl ModalHost {
    pub fn show(ctx: &Context, pane: Pane, look: &mut Look<'_>) -> bool {
        let Some(want) = pane.modal_size() else {
            return false;
        };
        let edge = theme::MODAL_EDGE + theme::MODAL_EDGE;
        let max_size = (ctx.content_rect().size() - Vec2::splat(edge)).max(Vec2::ZERO);
        let size = want.min(max_size);
        let modal = Modal::new(Id::unique(("prw-modal", pane))).show(ctx, |ui| {
            ui.set_width(size.x);
            ui.set_height(size.y);
            look.draw(ui, pane);
        });
        let cmd_w =
            modal.is_top_modal && ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::W));
        modal.should_close() || cmd_w
    }
}
