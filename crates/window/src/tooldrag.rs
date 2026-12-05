use crate::slot::Slot;
use crate::tool::Tool;
use eframe::egui::{
    Context, CursorIcon, Id, LayerId, Order, PointerButton, PopupAnchor, Pos2, Rect, Response,
    Tooltip,
};
use prw_ui::theme;

#[derive(Default)]
pub struct ToolDrag {
    tool: Option<Tool>,
    bars: Vec<(Slot, Slot, Rect)>,
    buttons: Vec<(Slot, Tool, Rect)>,
}

impl ToolDrag {
    pub fn begin_frame(&mut self) {
        self.bars.clear();
        self.buttons.clear();
    }

    pub fn held(&self) -> Option<Tool> {
        self.tool
    }

    pub fn saw_bar(&mut self, top: Slot, bottom: Slot, rect: Rect) {
        self.bars.push((top, bottom, rect));
    }

    pub fn saw_button(&mut self, slot: Slot, tool: Tool, response: &Response) {
        self.buttons.push((slot, tool, response.rect));
        if response.drag_started_by(PointerButton::Primary) {
            self.tool = Some(tool);
        }
    }
    pub fn target(&self, pointer: Pos2) -> Option<(Slot, usize)> {
        let &(top, bottom, bar) = self.bars.iter().find(|(_, _, bar)| bar.contains(pointer))?;
        let of = |slot: Slot| self.buttons.iter().filter(move |(own, _, _)| *own == slot);
        let top_edge = of(top)
            .map(|(_, _, rect)| rect.bottom())
            .fold(bar.top(), f32::max);
        let bottom_edge = of(bottom)
            .map(|(_, _, rect)| rect.top())
            .fold(bar.bottom(), f32::min);
        let slot = if pointer.y < f32::midpoint(top_edge, bottom_edge) {
            top
        } else {
            bottom
        };
        let at = of(slot)
            .filter(|(_, tool, rect)| Some(*tool) != self.tool && rect.center().y < pointer.y)
            .count();
        Some((slot, at))
    }
    pub fn frame(
        &mut self,
        ctx: &Context,
        zone: impl Fn(Slot) -> Rect,
    ) -> Option<(Tool, Slot, usize)> {
        let tool = self.tool?;
        ctx.set_cursor_icon(CursorIcon::Grabbing);
        let target = ctx
            .input(|i| i.pointer.latest_pos())
            .and_then(|pointer| self.target(pointer));
        if let Some((slot, _)) = target {
            let layer = LayerId::new(Order::Foreground, Id::unique("tool_drag"));
            let tint = theme::tokens(ctx).blue.gamma_multiply(theme::DROP_ZONE);
            ctx.layer_painter(layer)
                .rect_filled(zone(slot), theme::corner(), tint);
            Tooltip::always_open(
                ctx.clone(),
                layer,
                Id::unique("tool_drag"),
                PopupAnchor::Pointer,
            )
            .show(|ui| ui.label(format!("Move to {}", slot.place())));
        }
        if ctx.input(|i| i.pointer.primary_down()) {
            return None;
        }
        self.tool = None;
        target.map(|(slot, at)| (tool, slot, at))
    }
}
