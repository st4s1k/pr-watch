use crate::busyask::{BusyAsk, BusyWay};
use crate::prw::CardAction;
use eframe::egui::{Context, Id, Modal, RichText, Ui};
use prw_ui::dialogfoot::{Foot, Press, Pressed};
use prw_ui::theme::{self, semibold};

const CHOICES: [(Answer, &str, &str); 2] = [
    (
        Answer::Once,
        "Review once",
        "One full review of this PR now. Auto review stays off, so a new push waits for you.",
    ),
    (
        Answer::TurnOn,
        "Review and turn Auto review on",
        "The same, and every new push of this PR gets a review by itself from now on.",
    ),
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Answer {
    Waiting,
    Once,
    TurnOn,
    Cancel,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReviewAsk {
    key: String,
    repo: String,
    number: prw_types::PrNumber,
    title: String,
    go: CardAction,
    fresh: bool,
}

impl ReviewAsk {
    pub fn new(
        key: &str,
        repo: &str,
        number: prw_types::PrNumber,
        title: &str,
        go: CardAction,
    ) -> Self {
        ReviewAsk {
            key: key.into(),
            repo: repo.into(),
            number,
            title: title.into(),
            go,
            fresh: true,
        }
    }

    pub fn show(ctx: &Context, asking: &mut Option<ReviewAsk>) -> Vec<CardAction> {
        let Some(ask) = asking.as_mut() else {
            return Vec::new();
        };
        let modal = Modal::new(Id::unique("prw-review-ask")).show(ctx, |ui| ask.body(ui));
        ask.fresh = false;
        let answer = match modal.inner {
            Answer::Waiting if modal.should_close() => Answer::Cancel,
            answer => answer,
        };
        if answer == Answer::Waiting {
            return Vec::new();
        }
        let Some(ask) = asking.take() else {
            return Vec::new();
        };
        match answer {
            Answer::Waiting | Answer::Cancel => Vec::new(),
            Answer::Once => vec![ask.go],
            Answer::TurnOn => vec![
                CardAction::PrAutoReview {
                    key: ask.key,
                    repo: ask.repo,
                    number: ask.number,
                    on: true,
                },
                ask.go,
            ],
        }
    }

    fn body(&self, ui: &mut Ui) -> Answer {
        let t = theme::tokens(ui.ctx());
        ui.set_max_width(theme::DIALOG_WIDTH);
        ui.horizontal_wrapped(|ui| {
            let heading = format!("Review {} #{}", self.repo, self.number);
            ui.label(RichText::new(heading).font(semibold(theme::HEADING)));
            ui.label(RichText::new(format!("· {}", self.title)).color(t.muted));
        });
        ui.label(RichText::new("Auto review is off for this PR.").color(t.muted));
        ui.add_space(theme::SECTION_GAP);
        let mut answer = Answer::Waiting;
        for (picked, title, text) in CHOICES {
            let way = BusyWay {
                title: title.into(),
                text: text.into(),
            };
            let response = BusyAsk::way(ui, &way);
            if picked == Answer::Once && self.fresh {
                response.request_focus();
            }
            if response.clicked() {
                answer = picked;
            }
            ui.add_space(theme::ROW_GAP);
        }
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
}
