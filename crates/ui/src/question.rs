use crate::controls::{self, Kind};
use crate::theme::{self, semibold};
use crate::widgets;
use egui::{self, Context, Id, Image, Modal, RichText, Stroke, Ui};

pub struct Question<'a> {
    pub title: &'a str,
    pub lines: &'a [String],
    pub words: &'a str,
    pub icon: Option<Image<'a>>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Answer {
    Waiting,
    Yes,
    No,
}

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
        let yes = match question.icon {
            Some(icon) => controls::plain_button(ui, icon, question.words, Kind::Danger),
            None => widgets::main_button(ui, question.words),
        };
        match (yes.clicked(), cancel.clicked()) {
            (true, _) => Answer::Yes,
            (_, true) => Answer::No,
            _ => Answer::Waiting,
        }
    })
    .inner
}

pub fn show(ctx: &Context, question: Question<'_>, first: bool) -> Answer {
    let modal = Modal::new(Id::unique("prw-ui-question")).show(ctx, |ui| body(ui, question, first));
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
    widgets.inactive.weak_bg_fill = t.raised;
    widgets.inactive.bg_stroke = Stroke::new(1.0, t.raised_edge);
}
