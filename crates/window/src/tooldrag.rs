use crate::slot::Slot;
use crate::tool::Tool;
use eframe::egui::{
    Context, CursorIcon, Id, LayerId, Order, PointerButton, PopupAnchor, Pos2, Rect, Response,
    Shape, Stroke, Tooltip, Ui, Vec2,
};
use prw_ui::{theme, widgets};

#[derive(Default)]
pub struct ToolDrag {
    tool: Option<Tool>,
    bars: Vec<(Slot, Slot, Rect)>,
    buttons: Vec<(Slot, Tool, Rect)>,
    spot: Option<(Slot, usize)>,
    drawn: bool,
    glides: bool,
}

impl ToolDrag {
    pub fn begin_frame(&mut self) {
        self.bars.clear();
        self.buttons.clear();
        self.glides = self.drawn;
        self.drawn = self.tool.is_some();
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
    pub fn gap(&self, ui: &mut Ui, slot: Slot, at: usize, upwards: bool) {
        if self.tool.is_none() {
            return;
        }
        let open = self.spot == Some((slot, at));
        let step = theme::TOOL_BUTTON + theme::ICON_BAR_GAP;
        let glide = if self.glides { theme::TOOL_GLIDE } else { 0.0 };
        let room = ui.ctx().animate_value_with_time(
            Id::unique(("tool_gap", slot.place(), at)),
            if open { step } else { 0.0 },
            glide,
        );
        if open {
            Self::outline(ui, room - theme::ICON_BAR_GAP, upwards);
        }
        ui.add_space(room);
    }

    fn outline(ui: &Ui, height: f32, upwards: bool) {
        if height <= 0.0 {
            return;
        }
        let cursor = ui.cursor();
        let top = if upwards {
            cursor.bottom() - height
        } else {
            cursor.top()
        };
        let area = ui.max_rect();
        let spot =
            Rect::from_min_size(Pos2::new(area.left(), top), Vec2::new(area.width(), height));
        let stroke = Stroke::new(theme::KIT_STROKE, theme::tokens(ui.ctx()).blue);
        ui.painter().extend(Shape::dashed_line(
            &widgets::rounded_path(spot.shrink(theme::KIT_STROKE / 2.0), theme::RADIUS.into()),
            stroke,
            theme::TOOL_GAP_DASH,
            theme::TOOL_GAP_SPACE,
        ));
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
        if self.spot != target {
            self.spot = target;
            ctx.request_repaint();
        }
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
        self.spot = None;
        ctx.request_repaint();
        target.map(|(slot, at)| (tool, slot, at))
    }
}
