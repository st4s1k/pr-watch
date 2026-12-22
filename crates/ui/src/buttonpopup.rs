use crate::theme;
use egui::{Context, Frame, Popup, PopupCloseBehavior, Response, Stroke};

pub struct ButtonPopup;

impl ButtonPopup {
    pub fn under(button: &Response) -> Popup<'static> {
        Popup::from_toggle_button_response(button)
            .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
            .gap(f32::from(theme::RADIUS))
            .frame(Self::frame(&button.ctx))
    }

    pub fn frame(ctx: &Context) -> Frame {
        let t = theme::tokens(ctx);
        Frame::popup(&ctx.global_style())
            .fill(t.panel)
            .stroke(Stroke::new(theme::KIT_STROKE, t.hair))
            .inner_margin(theme::PAD_MARGIN)
    }
}
