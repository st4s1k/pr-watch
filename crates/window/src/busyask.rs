// The question when a press sends a PR to the front of a queue whose workers are all busy (DECISIONS "A PR you send to the
// front of a full queue asks how"): "All 2 PR-review workers are busy · Start web #78 now?". `prw` words it (`BusyQuestion`:
// the title, the line under it and each answer it offers). Pause <the review that started last> and start it, Add another
// worker and start it, or Wait at the front: one box each, a bold title over its words, and a click answers. "Do this every
// time" keeps the answer in Settings. Escape, a click outside and Cancel send nothing, so the PR stays at the front, as Wait.
// The first box takes the focus. The answer gives the press to send.
use crate::myprs::null_default;
use crate::prw::CardAction;
use eframe::egui::{
    self, Align, Context, Id, Layout, Modal, RichText, Role, Sense, Stroke, StrokeKind, Ui,
    WidgetInfo,
};
use prw_ui::question;
use prw_ui::theme::{self, semibold};
use serde::Deserialize;

/// One answer `prw` offers: its bold title and the words under it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct BusyWay {
    #[serde(deserialize_with = "null_default")]
    pub title: String,
    #[serde(deserialize_with = "null_default")]
    pub text: String,
}

/// The question as `prw` gives it, in the answer of Review now: the PR `key` (`repo#number`), the queue it waits in, the
/// title and the line under it, and the answers it offers (none for one that cannot be taken: nothing to pause, no worker to
/// add). `kept` is the answer the person kept with "Do this every time": the window sends it and asks nothing.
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
    /// The answers offered, in the order the question lists them: each with the word `prw` takes it by.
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

    /// The press that answers `how`, and keeps it for next time when `always`. None when the key names no PR.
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

/// What the person answered this frame.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Answer {
    Waiting,
    Way(&'static str),
    Cancel,
}

/// The question over the window while it is open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BusyAsk {
    question: BusyQuestion,
    /// "Do this every time" is ticked.
    always: bool,
    /// Not drawn yet: the first box takes the focus in its first frame only, so Tab can move off it.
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

    /// Draws the question while one is open. An answer closes it and gives back the press to send; Cancel, Escape and a click
    /// outside close it and send nothing.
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

    /// The question's body: its heading, one box for each answer, the keep switch and Cancel.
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
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            question::framed(ui);
            if ui.button("Cancel").clicked() {
                answer = Answer::Cancel;
            }
        });
        answer
    }

    /// One answer as a box across the dialog: its title in bold over its words, lit under the pointer and ringed while it has
    /// the focus. It is a button, named by its title.
    fn way(ui: &mut Ui, way: &BusyWay) -> egui::Response {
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
