// Devboard-only wrappers around `prw_ui::parts`: the frame's card rect recorder for tests and the `Icon` callout
// wrapper. The shared parts themselves live in `prw-ui`.
use crate::icons::Icon;
use crate::theme::{Tone, ICON_BOX};
use eframe::egui::{self, Id, Rect, Ui};
pub use prw_ui::parts::{
    code_job, cut, fact, facts, fill, grid, grid_least, pill, pill_within, quiet, row, Fact,
};

/// Where one card was drawn: its whole frame, and what its words took
#[derive(Clone, Debug)]
pub struct Drawn {
    pub key: String,
    pub frame: Rect,
    pub content: Rect,
}

fn record_id() -> Id {
    Id::unique("board-window-drawn")
}

/// Forgets the last frame's cards
pub fn start(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp(record_id(), Vec::<Drawn>::new()));
    crate::pin::start(ctx);
}

/// The cards of the last frame, in the order drawn
pub fn drawn(ctx: &egui::Context) -> Vec<Drawn> {
    ctx.data(|d| d.get_temp::<Vec<Drawn>>(record_id()))
        .unwrap_or_default()
}

pub fn record(ui: &Ui, key: &str, frame: Rect, content: Rect) {
    let d = Drawn {
        key: key.into(),
        frame,
        content,
    };
    ui.ctx()
        .data_mut(|m| m.get_temp_mut_or_default::<Vec<Drawn>>(record_id()).push(d));
}

/// A flat line in its tone: its icon, title, what explains it
pub fn callout(ui: &mut Ui, tone: Tone, icon: Icon, title: &str, detail: &str) {
    prw_ui::parts::callout(ui, tone, icon.image(ICON_BOX, tone.colour()), title, detail);
}
