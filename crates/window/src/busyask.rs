use crate::prw::CardAction;
use eframe::egui::{self, Context, Id, RichText, Role, Sense, Stroke, StrokeKind, Ui, WidgetInfo};
pub use prw_answers::actions::{BusyQuestion, BusyWay};
use prw_ui::controls;
use prw_ui::dialog::Dialog;
use prw_ui::dialogfoot::{Foot, Press, Pressed};
use prw_ui::theme::{self, semibold};

pub trait BusyQuestionUi {
    fn answer(&self, how: &str, always: bool) -> Option<CardAction>;
}

impl BusyQuestionUi for BusyQuestion {
    fn answer(&self, how: &str, always: bool) -> Option<CardAction> {
        let (repo, number) = self.key.split_once('#')?;
        Some(CardAction::Busy {
            key: self.key.clone(),
            repo: repo.to_string(),
            number: number.parse().ok()?,
            how: how.to_string(),
            always,
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Answer {
    Waiting,
    Way(&'static str),
    Cancel,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BusyAsk {
    question: BusyQuestion,
    always: bool,
    fresh: bool,
}

impl BusyAsk {
    pub fn new(question: BusyQuestion) -> Self {
        BusyAsk {
            question,
            always: false,
            fresh: true,
        }
    }

    pub fn show(ctx: &Context, asking: &mut Option<BusyAsk>) -> Option<CardAction> {
        let ask = asking.as_mut()?;
        let modal = Dialog::modal(ctx, Id::unique("prw-busy-ask")).show(ctx, |ui| ask.body(ui));
        ask.fresh = false;
        let answer = match modal.inner {
            Answer::Waiting if modal.should_close() => Answer::Cancel,
            answer => answer,
        };
        match answer {
            Answer::Waiting => None,
            Answer::Cancel => {
                *asking = None;
                None
            }
            Answer::Way(how) => asking
                .take()
                .and_then(|ask| ask.question.answer(how, ask.always)),
        }
    }

    fn body(&mut self, ui: &mut Ui) -> Answer {
        let t = theme::tokens(ui.ctx());
        ui.set_max_width(Dialog::max_width(ui, theme::DIALOG_WIDTH));
        ui.label(RichText::new(&self.question.title).font(semibold(theme::HEADING)));
        ui.label(RichText::new(&self.question.sub).color(t.muted));
        ui.add_space(theme::SECTION_GAP);
        let mut answer = Answer::Waiting;
        for (at, (how, way)) in self.question.ways().into_iter().enumerate() {
            let response = Self::way(ui, way);
            if at == 0 && self.fresh {
                response.request_focus();
            }
            if response.clicked() {
                answer = Answer::Way(how);
            }
            ui.add_space(theme::ROW_GAP);
        }
        ui.add_space(theme::SMALL_GAP);
        controls::checkbox(ui, &mut self.always, "Do this every time");
        ui.add_space(theme::SECTION_GAP);
        let foot = Foot {
            cancel: Some(Press::boxed("Cancel")),
            presses: &[],
            first: false,
        };
        if foot.show(ui) == Pressed::Cancel {
            answer = Answer::Cancel;
        }
        answer
    }

    pub(crate) fn way(ui: &mut Ui, way: &BusyWay) -> egui::Response {
        let t = theme::tokens(ui.ctx());
        let inner = ui.available_width() - theme::PAD * 2.0;
        let title = ui
            .painter()
            .layout(way.title.clone(), semibold(theme::BODY), t.text, inner);
        let words = ui.painter().layout(
            way.text.clone(),
            theme::regular(theme::BODY),
            t.muted,
            inner,
        );
        let high = theme::PAD * 2.0 + title.size().y + theme::TIGHT_GAP + words.size().y;
        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), high), Sense::click());
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, way.title.as_str()));
        let lit = response.hovered() || theme::forced_hover(ui.ctx());
        let fill = if lit { t.hover } else { t.raised };
        let edge = if response.has_focus() {
            t.blue
        } else {
            t.raised_edge
        };
        ui.painter().rect(
            rect,
            theme::corner(),
            fill,
            Stroke::new(theme::KIT_STROKE, edge),
            StrokeKind::Inside,
        );
        let left = rect.left() + theme::PAD;
        let top = rect.top() + theme::PAD;
        let below = top + title.size().y + theme::TIGHT_GAP;
        ui.painter().galley(egui::pos2(left, top), title, t.text);
        ui.painter().galley(egui::pos2(left, below), words, t.muted);
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    }
}
