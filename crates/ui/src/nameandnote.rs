use egui::Galley;
use std::sync::Arc;

pub struct NameAndNote {
    pub name: Arc<Galley>,
    pub note: Arc<Galley>,
}

impl NameAndNote {
    pub fn fit(
        room: f32,
        least: f32,
        name: impl Fn(f32) -> Arc<Galley>,
        note: impl FnOnce(f32) -> Arc<Galley>,
    ) -> Self {
        let whole = name(room);
        let note = note((room - whole.size().x).max(least));
        let left = room - note.size().x;
        let name = if whole.size().x > left {
            name(left)
        } else {
            whole
        };
        Self { name, note }
    }
}
