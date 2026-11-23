// The link to where a decision was made, which a question for others and Add a decision need before they send: a decision is
// cited by its link, never a name alone. A field for it, and the check `prw` makes too: an address starting `http://` or
// `https://`, with no space.
use eframe::egui::{accesskit::Role, TextEdit, Ui, WidgetInfo};
use prw_ui::theme;

/// The name of the field.
pub const NAME: &str = "Link to where it was decided";

/// What is said when a send has no link.
pub const MISSING: &str = "Add the link to where it was decided: a decision is cited by its link";

/// The link field.
pub struct LinkField;

impl LinkField {
    /// Draws the field over `link`.
    pub fn show(ui: &mut Ui, link: &mut String) {
        let field = ui.add(
            TextEdit::singleline(link)
                .hint_text(format!("{NAME} (https://\u{2026})"))
                .desired_width(f32::INFINITY),
        );
        field.widget_info(|| {
            let mut info = WidgetInfo::labeled(Role::TextInput, true, NAME);
            info.current_text_value = Some(link.clone());
            info
        });
        ui.add_space(theme::ROW_GAP);
    }

    /// Whether `link` is an address: `http` or `https`, then no space.
    pub fn is_link(link: &str) -> bool {
        let link = link.trim();
        let rest = link
            .strip_prefix("https://")
            .or_else(|| link.strip_prefix("http://"));
        rest.is_some_and(|rest| !rest.is_empty()) && !link.contains(char::is_whitespace)
    }

    /// The host of an address, else the address: what a link to where it was decided is called.
    pub fn host(link: &str) -> String {
        link.split("://")
            .nth(1)
            .and_then(|rest| rest.split('/').next())
            .map_or_else(|| link.to_string(), str::to_string)
    }
}
