use eframe::egui::containers::panel::PanelState;
use eframe::egui::{Id, Pos2, Rect, Ui, Vec2};

pub struct PanelGrip {
    id: Id,
    tall: bool,
    wanted: f32,
    dragging: bool,
}

impl PanelGrip {
    pub fn wide(ui: &Ui, salt: &'static str, wanted: f32) -> Self {
        Self::new(ui, salt, false, wanted)
    }

    pub fn tall(ui: &Ui, salt: &'static str, wanted: f32) -> Self {
        Self::new(ui, salt, true, wanted)
    }

    fn new(ui: &Ui, salt: &'static str, tall: bool, wanted: f32) -> Self {
        let id = ui.scope_id().with(salt);
        let dragging = ui
            .read_response(id.with("__resize"))
            .is_some_and(|handle| handle.dragged() || handle.drag_stopped());
        Self {
            id,
            tall,
            wanted,
            dragging,
        }
    }

    pub fn hold(&self, ui: &Ui) {
        if self.dragging {
            return;
        }
        let size = if self.tall {
            Vec2::new(0.0, self.wanted)
        } else {
            Vec2::new(self.wanted, 0.0)
        };
        let outer_rect = Rect::from_min_size(Pos2::ZERO, size);
        ui.data_mut(|d| d.insert_persisted(self.id, PanelState { outer_rect }));
    }

    pub fn kept(&self, kept: f32, drawn: f32) -> f32 {
        if self.dragging && (drawn - self.wanted).abs() > 0.5 {
            drawn.round()
        } else {
            kept
        }
    }
}
