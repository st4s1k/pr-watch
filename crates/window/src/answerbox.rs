// The box you write or paste an answer in, then send it: a field that grows with what you write, Send under it with the hint
// beside it. ⌘Return sends too. The reason a send was refused shows under it, in red. Questions for others, a ticket's own
// question and Add a decision draw it. It sends nothing: it says when the press was made.
use eframe::egui::{accesskit::Role, Key, RichText, TextEdit, Ui, WidgetInfo};
use prw_ui::theme;
use prw_ui::widgets;

/// The longest answer `prw` takes, in characters: a pasted Slack or Jira thread fits as it is.
const LONGEST: usize = 20_000;

/// How many lines the field shows at first; it grows with what is written.
const ROWS: usize = 3;

/// The hint beside Send.
pub const HINT: &str =
    "Write it, or paste the thread as it is. Return adds a line; \u{2318}Return sends.";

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
    /// Draws the box over `text`. True when Send, or ⌘Return in the field, was pressed with words in it.
    pub fn show(&self, ui: &mut Ui, text: &mut String) -> bool {
        let t = theme::tokens(ui.ctx());
        let field = ui.add(
            TextEdit::multiline(text)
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
        let mut pressed =
            field.has_focus() && ui.input(|i| i.modifiers.command && i.key_pressed(Key::Enter));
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
