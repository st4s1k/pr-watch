use crate::framelayout::FrameLayout;
use crate::look::Look;
use crate::panelgrip::PanelGrip;
use crate::panelsizes::PanelSizes;
use crate::slot::Slot;
use crate::tool::Tool;
use eframe::egui::{self, Frame, Margin, Panel, Stroke, Ui};
use prw_ui::{theme, widgets};

pub struct SlotPanelsOut {
    pub sizes: PanelSizes,
    pub close_tool: Option<Tool>,
}

pub struct SlotPanels<'a, 'b> {
    pub frame: &'a FrameLayout,
    pub look: &'a mut Look<'b>,
}

impl SlotPanels<'_, '_> {
    pub fn draw(&mut self, ui: &mut Ui) -> SlotPanelsOut {
        let middle = self.frame.middle_pane();
        let mut seen = self.frame.sizes;
        let mut close_tool = None;
        self.bottom(ui, &mut seen);
        if let Some(tool) = self.frame.filling_side() {
            let t = theme::tokens(ui.ctx());
            let fill = if tool == Tool::Repos { t.side } else { t.panel };
            egui::CentralPanel::default()
                .frame(Frame::new().fill(fill))
                .show(ui, |ui| {
                    if self.clip_filling_slot(ui, tool) {
                        close_tool = Some(tool);
                    }
                });
        } else {
            self.sides(ui, &mut seen);
            let t = theme::tokens(ui.ctx());
            egui::CentralPanel::default()
                .frame(Frame::new().fill(t.bg))
                .show(ui, |ui| self.look.draw(ui, middle));
        }
        SlotPanelsOut {
            sizes: seen,
            close_tool,
        }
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
        let least = Look::title_need(ui.ctx(), left.pane())
            .max(theme::SIDE_MIN)
            .min(max_half);
        let wanted = sizes.half_fit(ui.available_width());
        let grip = PanelGrip::wide(ui, "slot_left_bottom", wanted);
        grip.hold(ui);
        let half = Panel::left("slot_left_bottom")
            .resizable(true)
            .default_size(wanted.clamp(least, max_half))
            .size_range(least..=max_half)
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
        let left_tool = self.frame.shown_in(Slot::LeftTop);
        let right_tool = self.frame.shown_in(Slot::RightTop);
        let both_shown = left_tool.is_some() && right_tool.is_some();
        let left_max = if both_shown {
            PanelSizes::side_limit(width)
                .min((width - theme::CENTER_MIN - theme::SIDE_MIN).max(0.0))
        } else {
            PanelSizes::side_limit(width)
        };
        let left_width = if let Some(tool) = left_tool.filter(|_| left_max >= 1.0) {
            let name = "slot_left_top";
            let wanted = sizes.left.clamp(theme::SIDE_MIN.min(left_max), left_max);
            let grip = PanelGrip::wide(ui, name, wanted);
            grip.hold(ui);
            let drawn = self.side(ui, Panel::left(name), tool, wanted, left_max);
            seen.left = grip.kept(sizes.left, drawn);
            drawn
        } else {
            0.0
        };
        let right_max = PanelSizes::right_limit(width, left_width);
        if let Some(tool) = right_tool.filter(|_| right_max >= 1.0) {
            let name = "slot_right_top";
            let wanted = sizes.right_fit(width, left_width);
            let grip = PanelGrip::wide(ui, name, wanted);
            grip.hold(ui);
            let drawn = self.side(ui, Panel::right(name), tool, wanted, right_max);
            seen.right = grip.kept(sizes.right, drawn);
        }
    }

    fn side(&mut self, ui: &mut Ui, panel: Panel, tool: Tool, wanted: f32, max: f32) -> f32 {
        let t = theme::tokens(ui.ctx());
        let fill = if tool == Tool::Repos { t.side } else { t.panel };
        let least = Look::title_need(ui.ctx(), tool.pane())
            .max(theme::SIDE_MIN)
            .min(max);
        panel
            .resizable(true)
            .default_size(wanted.clamp(least, max))
            .size_range(least..=max)
            .frame(Frame::new().fill(fill))
            .show(ui, |ui| self.clip_slot(ui, tool))
            .response
            .rect
            .width()
    }

    fn clip_filling_slot(&mut self, ui: &mut Ui, tool: Tool) -> bool {
        let rect = ui.max_rect();
        ui.allocate_rect(rect, egui::Sense::hover());
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(rect)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        child.shrink_clip_rect(rect);
        let t = theme::tokens(child.ctx());
        let fill = if tool == Tool::Repos { t.side } else { t.panel };
        let bar = Frame::new()
            .fill(fill)
            .inner_margin(Margin::symmetric(theme::COVER_PAD_X, theme::ROW_MARGIN))
            .show(&mut child, |ui| {
                ui.set_width(ui.available_width());
                widgets::back_link(ui, "Back").clicked()
            });
        child.painter().hline(
            bar.response.rect.x_range(),
            bar.response.rect.bottom(),
            Stroke::new(theme::KIT_STROKE, t.edge),
        );
        self.look.tool_slot(&mut child, tool);
        bar.inner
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
