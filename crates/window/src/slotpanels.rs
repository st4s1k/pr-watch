use crate::framelayout::FrameLayout;
use crate::look::Look;
use crate::panelgrip::PanelGrip;
use crate::panelsizes::PanelSizes;
use crate::slot::Slot;
use crate::tool::Tool;
use eframe::egui::{self, Frame, Panel, Ui};
use prw_ui::theme;

pub struct SlotPanels<'a, 'b> {
    pub frame: &'a FrameLayout,
    pub look: &'a mut Look<'b>,
}

impl SlotPanels<'_, '_> {
    pub fn draw(&mut self, ui: &mut Ui) -> PanelSizes {
        let middle = self.frame.middle_pane();
        let mut seen = self.frame.sizes;
        self.bottom(ui, &mut seen);
        self.sides(ui, &mut seen);
        let t = theme::tokens(ui.ctx());
        egui::CentralPanel::default()
            .frame(Frame::new().fill(t.bg))
            .show(ui, |ui| self.look.draw(ui, middle));
        seen
    }

    fn bottom(&mut self, ui: &mut Ui, seen: &mut PanelSizes) {
        let left = self.frame.open_in(Slot::LeftBottom);
        let right = self.frame.open_in(Slot::RightBottom);
        if left.is_none() && right.is_none() {
            return;
        }
        let sizes = self.frame.sizes;
        let t = theme::tokens(ui.ctx());
        let max_bottom = PanelSizes::bottom_limit(ui.available_height());
        let wanted = sizes.bottom_fit(ui.available_height());
        let grip = PanelGrip::tall(ui, "slot_bottom", wanted);
        grip.hold(ui);
        let bottom = Panel::bottom("slot_bottom")
            .resizable(true)
            .default_size(wanted)
            .size_range(theme::BOTTOM_MIN..=max_bottom)
            .frame(Frame::new().fill(t.panel))
            .show(ui, |ui| match (left, right) {
                (Some(left), Some(right)) => Some(self.bottom_pair(ui, left, right)),
                (Some(tool), None) | (None, Some(tool)) => {
                    self.look.tool_slot(ui, tool);
                    None
                }
                (None, None) => None,
            });
        seen.bottom = grip.kept(sizes.bottom, bottom.response.rect.height());
        if let Some(half) = bottom.inner {
            seen.bottom_left = half;
        }
    }

    fn bottom_pair(&mut self, ui: &mut Ui, left: Tool, right: Tool) -> f32 {
        let sizes = self.frame.sizes;
        let t = theme::tokens(ui.ctx());
        let max_half = PanelSizes::half_limit(ui.available_width());
        let least = Look::title_need(ui.ctx(), left.pane()).max(theme::SIDE_MIN);
        let wanted = sizes.half_fit(ui.available_width());
        let grip = PanelGrip::wide(ui, "slot_left_bottom", wanted);
        grip.hold(ui);
        let half = Panel::left("slot_left_bottom")
            .resizable(true)
            .default_size(wanted.max(least))
            .size_range(least..=max_half.max(least))
            .frame(Frame::new().fill(t.panel))
            .show(ui, |ui| self.look.tool_slot(ui, left));
        egui::CentralPanel::default()
            .frame(Frame::new().fill(t.panel))
            .show(ui, |ui| self.look.tool_slot(ui, right));
        grip.kept(sizes.bottom_left, half.response.rect.width())
    }

    fn sides(&mut self, ui: &mut Ui, seen: &mut PanelSizes) {
        let sizes = self.frame.sizes;
        let width = ui.available_width();
        let left_max = PanelSizes::side_limit(width);
        let left_width = if let Some(tool) = self.frame.open_in(Slot::LeftTop) {
            let salt = "slot_left_top";
            let wanted = sizes.left_fit(width);
            let grip = PanelGrip::wide(ui, salt, wanted);
            grip.hold(ui);
            let drawn = self.side(ui, Panel::left(salt), tool, wanted, left_max);
            seen.left = grip.kept(sizes.left, drawn);
            drawn
        } else {
            0.0
        };
        if let Some(tool) = self.frame.open_in(Slot::RightTop) {
            let salt = "slot_right_top";
            let right_max = PanelSizes::right_limit(width, left_width);
            let wanted = sizes.right_fit(width, left_width);
            let grip = PanelGrip::wide(ui, salt, wanted);
            grip.hold(ui);
            let drawn = self.side(ui, Panel::right(salt), tool, wanted, right_max);
            seen.right = grip.kept(sizes.right, drawn);
        }
    }

    fn side(&mut self, ui: &mut Ui, panel: Panel, tool: Tool, wanted: f32, max: f32) -> f32 {
        let t = theme::tokens(ui.ctx());
        let fill = if tool == Tool::Repos { t.side } else { t.panel };
        let least = Look::title_need(ui.ctx(), tool.pane()).max(theme::SIDE_MIN);
        panel
            .resizable(true)
            .default_size(wanted.max(least))
            .size_range(least..=max.max(least))
            .frame(Frame::new().fill(fill))
            .show(ui, |ui| self.clip_slot(ui, tool))
            .response
            .rect
            .width()
    }

    fn clip_slot(&mut self, ui: &mut Ui, tool: Tool) {
        let rect = ui.max_rect();
        ui.allocate_rect(rect, egui::Sense::hover());
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(rect)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        child.shrink_clip_rect(rect);
        self.look.tool_slot(&mut child, tool);
    }
}
