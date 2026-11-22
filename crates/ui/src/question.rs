// A press that cannot be taken back asks first (DECISIONS "Every dangerous action asks first"; the maintainer, 2026-11-06:
// "all dangerous actions should have a confirmation dialog"). The question is an egui::Modal in the middle of the window:
// what goes in plain words, Cancel focused, the red button the press itself. Escape and a click outside answer Cancel.
// The window and the devboard both ask through it; each keeps its own question and what the red button sends.
use crate::controls::{self, Kind};
use crate::theme::{self, semibold};
use egui::{self, Context, Id, Image, Modal, RichText, Stroke, Ui};

/// What the question says: its title, what goes (a line each) and the press it asks about (its words and its icon)
pub struct Question<'a> {
    pub title: &'a str,
    pub lines: &'a [String],
    pub words: &'a str,
    pub icon: Image<'a>,
}

/// What the person answered this frame
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Answer {
    Waiting,
    Yes,
    No,
}

/// The question's body: title, lines, Cancel and the red button. `first` is the question's first frame: Cancel takes the
/// focus then only, so Tab can move off it.
pub fn body(ui: &mut Ui, question: Question<'_>, first: bool) -> Answer {
    let t = theme::tokens(ui.ctx());
    ui.set_max_width(theme::ASK_WIDTH);
    ui.label(RichText::new(question.title).font(semibold(theme::HEADING)));
    ui.add_space(theme::ROW_GAP);
    for line in question.lines {
        ui.label(RichText::new(line).color(t.muted));
    }
    ui.add_space(theme::SECTION_GAP);
    ui.horizontal(|ui| {
        framed(ui);
        let cancel = ui.button("Cancel");
        if first {
            cancel.request_focus();
        }
        let yes = controls::plain_button(ui, question.icon, question.words, Kind::Danger);
        match (yes.clicked(), cancel.clicked()) {
            (true, _) => Answer::Yes,
            (_, true) => Answer::No,
            _ => Answer::Waiting,
        }
    })
    .inner
}

/// The question over the window while one waits: draw it once a frame until it is answered. Escape and a click outside
/// answer No.
pub fn show(ctx: &Context, question: Question<'_>, first: bool) -> Answer {
    let modal = Modal::new(Id::unique("prw-ui-question")).show(ctx, |ui| body(ui, question, first));
    match modal.inner {
        Answer::Waiting if modal.should_close() => Answer::No,
        answer => answer,
    }
}

/// The two answers keep a fill and an edge at rest, the look every button had before the flat one (the maintainer,
/// 2026-11-14, look A). A dialog's other buttons take the same look.
pub fn framed(ui: &mut Ui) {
    if theme::forced_hover(ui.ctx()) {
        return; // the UI kit's Hover state draws the hovered look: the resting frame would cover it
    }
    let t = theme::tokens(ui.ctx());
    let widgets = &mut ui.style_mut().visuals.widgets;
    widgets.inactive.weak_bg_fill = t.raised;
    widgets.inactive.bg_stroke = Stroke::new(1.0, t.raised_edge);
}
