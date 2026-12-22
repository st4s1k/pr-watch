use crate::prw::CardAction;
use eframe::egui::Context;
use prw_ui::dialogfoot::Press;
use prw_ui::question::{self, Answer, Question};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ask {
    pub title: String,
    pub sub: String,
    pub words: String,
    pub action: CardAction,
    calm: bool,
    fresh: bool,
}

impl Ask {
    pub fn new(title: &str, sub: &str, words: &str, action: CardAction) -> Self {
        Self::with_tone(title, sub, words, action, false)
    }

    pub fn calm(title: &str, sub: &str, words: &str, action: CardAction) -> Self {
        Self::with_tone(title, sub, words, action, true)
    }

    fn with_tone(title: &str, sub: &str, words: &str, action: CardAction, calm: bool) -> Self {
        Ask {
            title: title.into(),
            sub: sub.into(),
            words: words.into(),
            action,
            calm,
            fresh: true,
        }
    }

    pub fn show(ctx: &Context, asking: &mut Option<Ask>) -> Option<CardAction> {
        let asked = asking.as_mut()?;
        let question = Question {
            title: &asked.title,
            lines: std::slice::from_ref(&asked.sub),
            yes: if asked.calm {
                Press::main(&asked.words)
            } else {
                Press::danger(&asked.words)
            },
        };
        let answer = question::show(ctx, question, asked.fresh);
        asked.fresh = false;
        match answer {
            Answer::Yes => asking.take().map(|asked| asked.action),
            Answer::No => {
                *asking = None;
                None
            }
            Answer::Waiting => None,
        }
    }
}
