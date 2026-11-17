// The UI kit button (the maintainer, 2026-11-15, "icon only, left of Status", "B1 swatch-book"): a flat icon in the
// header's right group, left of Status. A press runs `prw-dev run ui-kit`, which opens the UI kit of the installed PR
// Watch in its own window; a failure is a line in Notifications.
use crate::icons::Icon;
use crate::run::cmd;
use crate::theme::TEXT;
use crate::Board;
use eframe::egui::{self, Ui};

const SIZE: f32 = 16.0; // the icon
const BOX: f32 = 22.0; // the square it sits in

/// The UI kit button of the header
pub struct UiKitButton;

impl UiKitButton {
/// How wide the button is drawn, with the space beside it: the header's fit counts on it
pub const WIDTH: f32 = BOX + 12.0;

/// The button, drawn inside the header's right-to-left layout
pub fn show(ui: &mut Ui, b: &mut Board) {
    ui.add_space(12.0);
    let r = ui
        .add_sized(
            [BOX, BOX],
            egui::Button::image(Icon::SwatchBook.image(SIZE, TEXT))
                .image_tint_follows_text_color(true)
                .frame_when_inactive(false),
        )
        .on_hover_text("Opens the UI kit of the installed PR Watch in its own window.");
    r.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Button, true, "UI kit"));
    if r.clicked() {
        b.press("UI kit", cmd(&["ui-kit"]));
    }
}
}
