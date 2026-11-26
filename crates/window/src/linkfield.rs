use eframe::egui::{accesskit::Role, TextEdit, Ui, WidgetInfo};
use prw_ui::theme;

pub const NAME: &str = "Link to where it was decided";

pub const MISSING: &str = "Add the link to where it was decided: a decision is cited by its link";

pub struct LinkField;

impl LinkField {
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

    pub fn is_link(link: &str) -> bool {
        let link = link.trim();
        let rest = link
            .strip_prefix("https://")
            .or_else(|| link.strip_prefix("http://"));
        rest.is_some_and(|rest| !rest.is_empty()) && !link.contains(char::is_whitespace)
    }

    pub fn host(link: &str) -> String {
        link.split("://")
            .nth(1)
            .and_then(|rest| rest.split('/').next())
            .map_or_else(|| link.to_string(), str::to_string)
    }
}
