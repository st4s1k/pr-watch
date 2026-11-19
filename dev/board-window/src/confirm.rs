// A press that cannot be taken back asks first (the maintainer, 2026-11-06 10:13: "all dangerous actions should have a
// confirmation dialog"; 10:27: the devboard's Stop now). The question is an egui::Modal in the middle of the window:
// what goes in plain words, Cancel focused, the red button the press itself. Escape and a click outside answer Cancel.
// It is kept in egui's memory, so a control asks with `ask` from anywhere and `show` draws it once a frame.
use crate::controls::{plain_button, Kind};
use crate::icons::Icon;
use crate::run::Cmd;
use crate::theme::{semibold, HEADING, TEXT2};
use crate::Board;
use eframe::egui::{self, RichText, Ui};

/// The question: its title, what goes (a line each), the press it asks about (its words as recorded, its icon, its command)
#[derive(Clone)]
pub struct Ask {
    pub title: String,
    pub lines: Vec<String>,
    pub words: String,
    pub icon: Icon,
    pub cmd: Cmd,
    fresh: bool, // not drawn yet: Cancel takes the focus in its first frame only, so Tab can move off it
}

impl Ask {
    pub fn new(title: &str, lines: Vec<String>, words: &str, icon: Icon, cmd: Cmd) -> Self {
        Self { title: title.into(), lines, words: words.into(), icon, cmd, fresh: true }
    }
}

fn slot() -> egui::Id {
    egui::Id::unique("board-window-ask")
}

fn want_slot() -> egui::Id {
    egui::Id::unique("board-window-want-stop-now")
}

/// Marks that the Stop now question is wanted (the menu bar icon asked); the board asks it once it has read
pub fn want_stop_now(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp(want_slot(), true));
    ctx.request_repaint();
}

/// Whether the Stop now question was wanted; takes the mark
pub fn take_stop_now(ctx: &egui::Context) -> bool {
    ctx.data_mut(|d| d.remove_temp::<bool>(want_slot())).unwrap_or(false)
}

/// Puts the question up; the next frame draws it
pub fn ask(ctx: &egui::Context, question: Ask) {
    ctx.data_mut(|d| d.insert_temp(slot(), question));
    ctx.request_repaint();
}

/// Draws the question while one waits: the red button runs its press, anything else drops it
pub fn show(ui: &mut Ui, b: &mut Board) {
    let ctx = ui.ctx().clone();
    let Some(mut question) = ctx.data(|d| d.get_temp::<Ask>(slot())) else { return };
    let (mut yes, mut no) = (false, false);
    let modal = egui::Modal::new(egui::Id::unique("board-window-ask-modal")).show(&ctx, |ui| {
        ui.set_max_width(380.0);
        ui.label(RichText::new(&question.title).font(semibold(HEADING)));
        ui.add_space(4.0);
        for line in &question.lines {
            ui.label(RichText::new(line).color(TEXT2));
        }
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            framed(ui.style_mut()); // the two answers keep a frame
            let cancel = ui.button("Cancel");
            if question.fresh {
                cancel.request_focus();
            }
            no = cancel.clicked();
            yes = plain_button(ui, question.icon, &question.words, Kind::Danger).clicked();
        });
    });
    no |= modal.should_close();
    if yes {
        b.press(question.words.clone(), question.cmd.clone());
    }
    if yes || no {
        ctx.data_mut(|d| d.remove::<Ask>(slot()));
    } else if question.fresh {
        question.fresh = false;
        ctx.data_mut(|d| d.insert_temp(slot(), question));
    }
}

/// The look every button had before the flat one: a fill and an edge at rest (the maintainer, 2026-11-14, look A: the confirm's two buttons keep it)
fn framed(style: &mut egui::Style) {
    let w = &mut style.visuals.widgets;
    w.inactive.weak_bg_fill = crate::theme::RAISED;
    w.inactive.bg_stroke = egui::Stroke::new(1.0, egui::Color32::from_rgb(0x45, 0x4d, 0x5d));
}
