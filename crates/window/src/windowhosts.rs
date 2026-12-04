use crate::look::Look;
use crate::standalone::Standalone;
use eframe::egui::{self, Context, Frame, Key, ViewportClass};
use prw_ui::theme;

pub struct WindowHosts;

impl WindowHosts {
    pub fn draw(ctx: &Context, windows: &mut Vec<Standalone>, look: &mut Look<'_>) {
        let mut closed = Vec::new();
        for window in windows.clone() {
            let mut close = false;
            ctx.show_viewport_immediate(window.viewport_id(), window.builder(), |ui, class| {
                let t = theme::tokens(ui.ctx());
                egui::CentralPanel::default()
                    .frame(Frame::new().fill(t.bg))
                    .show(ui, |ui| look.draw(ui, window.pane()));
                close = Self::close_asked(ui.ctx(), class);
            });
            if close {
                closed.push(window);
            }
        }
        for window in closed {
            windows.retain(|open| *open != window);
            if *look.focused == Some(window.pane()) {
                *look.focused = None;
            }
        }
    }

    pub fn close_asked(ctx: &Context, class: ViewportClass) -> bool {
        ctx.input(|input| {
            let button =
                class != ViewportClass::EmbeddedWindow && input.viewport().close_requested();
            button || (input.modifiers.command && input.key_pressed(Key::W))
        })
    }
}
