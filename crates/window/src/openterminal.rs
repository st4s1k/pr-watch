// Open terminal: the blue word that shows a session's screen in the Sessions pane, view only. A started ticket's card, a
// running review's Review row and a ticket's row all draw it through this one type. The window has no typing terminal;
// typing stays in your own terminal (`prw attach`).
use crate::sessions::Watch;
use eframe::egui::Ui;
use prw_ui::widgets;

/// The word, and what it says under the pointer.
const WORDS: &str = "Open terminal";
const TIP: &str =
    "Its screen in the Sessions pane: view only. Type into it with prw attach in your own terminal";

/// Open terminal for the session `prw` named.
pub struct OpenTerminal<'a> {
    pub session: &'a Watch,
}

impl OpenTerminal<'_> {
    /// Draws the word. The session to show is Some when it was pressed.
    pub fn show(&self, ui: &mut Ui) -> Option<Watch> {
        let word = widgets::link(ui, WORDS, false).on_hover_text(TIP);
        word.clicked().then(|| self.session.clone())
    }
}
