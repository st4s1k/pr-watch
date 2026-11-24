use crate::sendkey::SendKey;
use eframe::egui::{accesskit::Role, RichText, TextEdit, Ui, WidgetInfo};
use prw_ui::theme;
use prw_ui::widgets;

/// The longest answer `prw` takes, in characters: a pasted Slack or Jira thread fits as it is.
const LONGEST: usize = 20_000;

/// How many lines the field shows at first; it grows with what is written.
const ROWS: usize = 3;

/// The hint beside Send.
pub const HINT: &str =
    "Write it, or paste the thread as it is. Return sends; Shift+Return adds a line.";

/// One answer box: the name of its field (its accessible name), the words of its Send, and what to say beside it.
pub struct AnswerBox<'a> {
    pub field: &'a str,
    pub send: &'a str,
    pub hint: &'a str,
    /// Why the last send was refused.
    pub why: Option<&'a str>,
    /// A press is on its way: Send waits.
    pub busy: bool,
}

impl AnswerBox<'_> {
    pub fn show(&self, ui: &mut Ui, text: &mut String) -> bool {
        let t = theme::tokens(ui.ctx());
        let id = ui.next_auto_id();
        ui.skip_ahead_auto_ids(1);
        let mut pressed = ui.memory(|memory| memory.has_focus(id)) && SendKey::take(ui, id);
        let field = ui.add(
            TextEdit::multiline(text)
                .id(id)
                .desired_rows(ROWS)
                .desired_width(f32::INFINITY)
                .char_limit(LONGEST)
                .hint_text(self.field),
        );
        field.widget_info(|| {
            let mut info = WidgetInfo::labeled(Role::MultilineTextInput, true, self.field);
            info.current_text_value = Some(text.clone());
            info
        });
        ui.horizontal_wrapped(|ui| {
            ui.add_enabled_ui(!self.busy, |ui| {
                pressed |= widgets::main_button(ui, self.send).clicked();
            });
            ui.label(RichText::new(self.hint).color(t.faint));
        });
        if let Some(why) = self.why {
            ui.label(RichText::new(why).color(t.red));
        }
        pressed && !self.busy && !text.trim().is_empty()
    }
}
