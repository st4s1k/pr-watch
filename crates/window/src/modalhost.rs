use crate::look::Look;
use crate::pane::Pane;
use eframe::egui::{pos2, Context, Id, Key, Modifiers, Rect, UiBuilder, Vec2};
use prw_ui::dialog::Dialog;
use prw_ui::{controls, theme};

pub struct ModalHost;

impl ModalHost {
    pub fn show(ctx: &Context, pane: Pane, look: &mut Look<'_>) -> bool {
        let Some(want) = pane.modal_size() else {
            return false;
        };
        let max_size = Dialog::room(ctx).max(Vec2::ZERO);
        let floor = want.min(max_size);
        let size = if pane.modal_grows() {
            let need = Self::content_height(ctx, pane).unwrap_or(floor.y);
            Vec2::new(floor.x, need.clamp(floor.y, max_size.y))
        } else {
            floor
        };
        let ground = theme::dialog_frame(&ctx.global_style()).fill(theme::tokens(ctx).bg);
        let modal = Dialog::modal(ctx, Id::unique(("prw-modal", pane))).frame(ground);
        let modal = modal.show(ctx, |ui| {
            ui.set_width(size.x);
            ui.set_height(size.y);
            let head = ui.max_rect();
            look.draw(ui, pane);
            let spot = Rect::from_min_size(
                pos2(head.right() - theme::ICON_BUTTON.x, head.top()),
                theme::ICON_BUTTON,
            );
            ui.painter().rect_filled(spot, theme::corner(), ground.fill);
            let mut mark = ui.new_child(UiBuilder::new().max_rect(spot));
            controls::close_mark(&mut mark, "Close").clicked()
        });
        let cmd_w =
            modal.is_top_modal && ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::W));
        modal.inner || modal.should_close() || cmd_w
    }

    pub fn record_content_height(ctx: &Context, pane: Pane, height: f32) {
        let height = height.ceil();
        let known = Self::content_height(ctx, pane);
        if known.is_none_or(|known| (known - height).abs() > 0.5) {
            ctx.data_mut(|data| data.insert_temp(Self::height_key(pane), height));
            ctx.request_repaint();
        }
    }

    fn content_height(ctx: &Context, pane: Pane) -> Option<f32> {
        ctx.data(|data| data.get_temp(Self::height_key(pane)))
    }

    fn height_key(pane: Pane) -> Id {
        Id::unique(("prw-modal-content-height", pane))
    }
}
