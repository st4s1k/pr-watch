use crate::dialog::Dialog;
use crate::dialogfoot::{Foot, Press, Pressed};
use crate::theme::{self, semibold};
use egui::{self, Context, Id, RichText, Stroke, Ui};

pub struct Question<'a> {
    pub title: &'a str,
    pub lines: &'a [String],
    pub yes: Press<'a>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Answer {
    Waiting,
    Yes,
    No,
}

pub fn body(ui: &mut Ui, question: Question<'_>, first: bool) -> Answer {
    let t = theme::tokens(ui.ctx());
    ui.set_max_width(Dialog::max_width(ui, theme::ASK_WIDTH));
    ui.label(RichText::new(question.title).font(semibold(theme::HEADING)));
    ui.add_space(theme::ROW_GAP);
    for line in question.lines {
        ui.label(RichText::new(line).color(t.muted));
    }
    ui.add_space(theme::SECTION_GAP);
    let foot = Foot {
        cancel: Some(Press::boxed("Cancel")),
        presses: &[question.yes],
        first,
    };
    match foot.show_holding_cancel(ui) {
        Pressed::Press(_) => Answer::Yes,
        Pressed::Cancel => Answer::No,
        Pressed::Waiting => Answer::Waiting,
    }
}

pub fn show(ctx: &Context, question: Question<'_>, first: bool) -> Answer {
    let modal =
        Dialog::modal(ctx, Id::unique("prw-ui-question")).show(ctx, |ui| body(ui, question, first));
    match modal.inner {
        Answer::Waiting if modal.should_close() => Answer::No,
        answer => answer,
    }
}

pub fn framed(ui: &mut Ui) {
    if theme::forced_hover(ui.ctx()) {
        return;
    }
    let t = theme::tokens(ui.ctx());
    let widgets = &mut ui.style_mut().visuals.widgets;
    widgets.inactive.weak_bg_fill = t.face;
    widgets.inactive.bg_stroke = Stroke::new(1.0, t.raised_edge);
}
