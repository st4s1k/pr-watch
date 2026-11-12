// A lane's body in the tree look (the maintainer, 2026-10-30: "I also like the chevrons and lines creates a clear
// separation and direction to follow"): one step in under its header, a guide line down its left.
use crate::theme::LINE;
use crate::Board;
use eframe::egui::{Frame, Id, Margin, Rect, Stroke, Ui};

/// How far a lane's parts sit in under its header: one fold arrow and its gap, so a part's arrow stands under the
/// lane's icon and its title under the lane's name
pub const STEP: f32 = 20.0;

/// More air over a lane's line, so a lane is told from a part by its gap as well as its step in
pub const LANE_GAP: f32 = 10.0;

/// The body one step in, with a guide line from just under the header's fold arrow to the body's end, as the guides of
/// IntelliJ's and VS Code's trees. `title` is the header's row
pub fn tree(ui: &mut Ui, b: &mut Board, title: Rect, body: impl FnOnce(&mut Ui, &mut Board)) {
    let x = ui.max_rect().left() + 8.0; // the fold arrow's middle: its 16 pt box, 8 pt in
    let from = title.bottom() - 4.0; // just under the arrow
    let outer = guide(ui);
    ui.data_mut(|d| d.insert_temp(guide_id(), Some(x)));
    let inside = Frame::new()
        .inner_margin(Margin {
            left: STEP as i8,
            ..Margin::ZERO
        })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            body(ui, b)
        });
    ui.data_mut(|d| d.insert_temp(guide_id(), outer));
    let to = inside.response.rect.bottom() - 2.0;
    ui.painter().vline(x, from..=to, Stroke::new(1.0, LINE));
}

fn guide_id() -> Id {
    Id::unique("tree guide")
}

/// The x of the guide line of the tree being drawn now, if any: a section line inside a tree starts there, a branch off
/// it (the maintainer, 2026-11-13: the line between nested lanes "should start from the vertical chevron line")
pub fn guide(ui: &Ui) -> Option<f32> {
    ui.data(|d| d.get_temp::<Option<f32>>(guide_id())).flatten()
}
