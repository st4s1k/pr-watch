// What a fold row's owner cell offers next to who acts, as `prw` gives it: a press (Push, Mark it ready on GitHub, Try
// the merge again), Start a fix session on a call no session holds, or the words that say which session holds it. The
// window draws the offer and sends its press back; it works out none of them.
use crate::inplace::InPlace;
use crate::myprs::{Card, FoldOwner};
use crate::pending::Pending;
use crate::prw::CardAction;
use eframe::egui::{Label, RichText, TextWrapMode, Ui};
use prw_ui::theme;
use prw_ui::widgets;

const START: &str = "Start a fix session";
const START_TIP: &str = "PR Watch starts a fix session for this PR now";

pub enum OwnerOffer {
    /// Blue words that send `action` when pressed.
    Press {
        words: String,
        tip: String,
        action: CardAction,
    },
    /// Plain words: no press is offered.
    Said(String),
}

impl OwnerOffer {
    /// The offer of `owner`'s cell on a row of `card`, none when `prw` gives none.
    pub fn of(card: &Card, owner: &FoldOwner) -> Option<Self> {
        if let Some(press) = owner.again.as_ref().filter(|press| !press.word.is_empty()) {
            return Some(Self::Press {
                words: press.words.clone(),
                tip: press.tip.clone(),
                action: CardAction::Press {
                    key: card.key.clone(),
                    repo: card.repo.clone(),
                    number: card.number,
                    word: press.word.clone(),
                },
            });
        }
        match (owner.start, owner.holds.is_empty()) {
            (false, _) => None,
            (true, false) => Some(Self::Said(format!("{} holds it", owner.holds))),
            (true, true) => Some(Self::Press {
                words: START.into(),
                tip: START_TIP.into(),
                action: CardAction::Start {
                    key: card.key.clone(),
                    repo: card.repo.clone(),
                    number: card.number,
                },
            }),
        }
    }

    pub fn words(&self, pending: &Pending) -> &str {
        match self {
            Self::Press { words, action, .. } => {
                InPlace::of(pending, action).words().unwrap_or(words)
            }
            Self::Said(said) => said,
        }
    }

    pub fn reason(&self, ui: &mut Ui, pending: &Pending) {
        if let Self::Press { action, .. } = self {
            InPlace::of(pending, action).reason(ui);
        }
    }

    /// Draws the offer; a press gives its action when it is clicked.
    pub fn draw(&self, ui: &mut Ui, pending: &Pending) -> Option<CardAction> {
        match self {
            Self::Press { words, tip, action } => {
                if InPlace::of(pending, action).draw(ui) {
                    return None;
                }
                widgets::link(ui, words, false)
                    .on_hover_text(tip)
                    .clicked()
                    .then(|| action.clone())
            }
            Self::Said(said) => {
                let t = theme::tokens(ui.ctx());
                let words = RichText::new(said)
                    .font(theme::regular(theme::BODY))
                    .color(t.muted);
                ui.add(Label::new(words).wrap_mode(TextWrapMode::Extend));
                None
            }
        }
    }
}
