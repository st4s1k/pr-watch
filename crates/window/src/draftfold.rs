// A draft a question names, its text in a fold under the question: "Draft · <file name>", closed at first. Open, the file's text
// as written and Copy, which puts the whole text on the clipboard and says "Copied" for two seconds. The text is read when the
// fold opens (`GET /api/tickets/draft`); a file that is gone says "Draft not found: <name>".
use crate::folds::Folds;
use crate::ticketasks::TicketAsks;
use crate::tickets::DraftRef;
use eframe::egui::{self, Pos2, RichText, Role, Sense, Ui, WidgetInfo};
use prw_ui::theme;
use prw_ui::widgets;
use std::time::Duration;

/// How long Copy says "Copied".
const COPIED_FOR: Duration = Duration::from_secs(2);

/// The fold of one draft.
pub struct DraftFold<'a> {
    pub draft: &'a DraftRef,
}

impl DraftFold<'_> {
    /// Draws the fold. Opening it asks for the draft to be read.
    pub fn show(&self, ui: &mut Ui, folds: &mut Folds, asks: &mut TicketAsks) {
        let DraftRef { key, name } = self.draft;
        let fold = Folds::draft(key, name);
        let open = folds.open(&fold, false);
        if self.header(ui, name, open) {
            folds.keep(&fold, !open);
        }
        if !open {
            return;
        }
        asks.want_draft(key, name);
        let t = theme::tokens(ui.ctx());
        let (text, failed) = match asks.draft(key, name) {
            Some(feed) => (
                feed.answer.as_ref().map(|draft| draft.text.clone()),
                feed.failed.clone(),
            ),
            None => (None, None),
        };
        ui.horizontal(|ui| {
            ui.add_space(theme::CARET + theme::PAD);
            ui.vertical(|ui| match (text, failed) {
                (Some(text), _) => {
                    ui.add(widgets::selectable(RichText::new(&text).color(t.text)).wrap());
                    Self::copy(ui, &text);
                }
                (None, Some(why)) => {
                    ui.label(RichText::new(why).color(t.red));
                }
                (None, None) => {
                    ui.label(RichText::new("Reading the draft\u{2026}").color(t.muted));
                }
            });
        });
    }

    /// "Draft · name" with its caret: true when it was pressed.
    fn header(&self, ui: &mut Ui, name: &str, open: bool) -> bool {
        let t = theme::tokens(ui.ctx());
        let words = format!("Draft \u{b7} {name}");
        let galley =
            ui.painter()
                .layout_no_wrap(words.clone(), theme::regular(theme::BODY), t.muted);
        let size = egui::vec2(
            theme::CARET + theme::TIGHT_GAP + galley.size().x,
            theme::ROW,
        );
        let (rect, response) = ui.allocate_exact_size(size, Sense::click());
        response.widget_info(|| WidgetInfo::selected(Role::Button, true, open, words.as_str()));
        widgets::caret(
            ui,
            Pos2::new(rect.left() + theme::CARET / 2.0, rect.center().y),
            open,
        );
        let colour = if response.hovered() { t.text } else { t.muted };
        ui.painter().galley(
            Pos2::new(
                rect.left() + theme::CARET + theme::TIGHT_GAP,
                rect.center().y - galley.size().y / 2.0,
            ),
            galley,
            colour,
        );
        response.clicked()
    }

    /// Copy, saying "Copied" for a moment after it was pressed.
    fn copy(ui: &mut Ui, text: &str) {
        let id = ui.make_persistent_id(("draft copied", text));
        let now = ui.input(|i| i.time);
        let at: Option<f64> = ui.data(|d| d.get_temp(id));
        let copied = at.is_some_and(|at| now - at < COPIED_FOR.as_secs_f64());
        if copied {
            ui.ctx().request_repaint_after(COPIED_FOR);
        }
        let words = if copied { "Copied" } else { "Copy" };
        if widgets::link(ui, words, false).clicked() {
            ui.ctx().copy_text(text.to_string());
            ui.data_mut(|d| d.insert_temp(id, now));
        }
    }
}
