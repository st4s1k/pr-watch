use crate::inplace::InPlace;
use crate::myprs::{Card, FoldOwner};
use crate::pending::Pending;
use crate::prw::CardAction;
use eframe::egui::{Label, RichText, TextWrapMode, Ui};
use prw_types::AskFor;
use prw_ui::theme;
use prw_ui::widgets;

const START: &str = "Start a fix session";
const START_TIP: &str = "PR Watch starts a fix session for this PR now";

pub enum OwnerOffer {
    Press {
        words: String,
        tip: String,
        action: CardAction,
    },
    Said(String),
}

impl OwnerOffer {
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
                    auto: false,
                    ask: AskFor::Full,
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
