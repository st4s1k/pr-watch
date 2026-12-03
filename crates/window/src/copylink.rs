use eframe::egui::{Id, Response, Ui};
use prw_ui::widgets;
use std::time::Duration;

const COPIED_FOR: Duration = Duration::from_secs(2);

pub struct CopyLink;

impl CopyLink {
    pub fn words<'a>(ui: &Ui, key: &str, words: &'a str) -> &'a str {
        if Self::copied(ui, Self::id(ui, key)) {
            "Copied"
        } else {
            words
        }
    }

    pub fn show(ui: &mut Ui, key: &str, words: &str) -> Response {
        let id = Self::id(ui, key);
        let words = Self::words(ui, key, words);
        if words == "Copied" {
            ui.ctx().request_repaint_after(COPIED_FOR);
        }
        let response = widgets::link(ui, words, false);
        if response.clicked() {
            let now = ui.input(|i| i.time);
            ui.data_mut(|d| d.insert_temp(id, now));
        }
        response
    }

    fn id(ui: &Ui, key: &str) -> Id {
        ui.make_persistent_id(("copied", key))
    }

    fn copied(ui: &Ui, id: Id) -> bool {
        let now = ui.input(|i| i.time);
        let at: Option<f64> = ui.data(|d| d.get_temp(id));
        at.is_some_and(|at| now - at < COPIED_FOR.as_secs_f64())
    }
}
