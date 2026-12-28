use crate::sessions::Watch;
use eframe::egui::Ui;
use prw_ui::widgets;

const WORDS: &str = "Open terminal";
const TIP: &str =
    "Its screen in the Sessions pane: view only. Type into it with prw attach in your own terminal";

pub struct OpenTerminal<'a> {
    pub session: &'a Watch,
}

impl OpenTerminal<'_> {
    pub fn show(&self, ui: &mut Ui) -> Option<Watch> {
        let word = widgets::tooltip(widgets::link(ui, WORDS, false), TIP);
        word.clicked().then(|| self.session.clone())
    }
}
