use crate::myprs::null_default;
use crate::prw::CardAction;
use eframe::egui::{
    self, Context, Id, Modal, RichText, Role, Sense, Stroke, StrokeKind, Ui, WidgetInfo,
};
use prw_ui::dialogfoot::{Foot, Press, Pressed};
use prw_ui::theme::{self, semibold};
use serde::Deserialize;

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct BusyWay {
    #[serde(deserialize_with = "null_default")]
    pub title: String,
    #[serde(deserialize_with = "null_default")]
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct BusyQuestion {
    #[serde(deserialize_with = "null_default")]
    pub key: String,
    #[serde(deserialize_with = "null_default")]
    pub queue: String,
    #[serde(deserialize_with = "null_default")]
    pub title: String,
    #[serde(deserialize_with = "null_default")]
    pub sub: String,
    pub pause: Option<BusyWay>,
    pub add: Option<BusyWay>,
    pub wait: Option<BusyWay>,
    pub kept: Option<String>,
}

impl BusyQuestion {
    pub fn ways(&self) -> Vec<(&'static str, &BusyWay)> {
        [
            ("pause", &self.pause),
            ("add", &self.add),
            ("wait", &self.wait),
        ]
        .into_iter()
        .filter_map(|(how, way)| way.as_ref().map(|way| (how, way)))
        .collect()
    }

    pub fn answer(&self, how: &str, always: bool) -> Option<CardAction> {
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
        let modal = Modal::new(Id::unique("prw-busy-ask")).show(ctx, |ui| ask.body(ui));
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
        ui.set_max_width(theme::DIALOG_WIDTH);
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
        ui.checkbox(&mut self.always, "Do this every time");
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
