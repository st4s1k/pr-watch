// A press that cannot be taken back asks first (DECISIONS "Every dangerous action asks first"). The question is
// `prw_ui::question`, the one the devboard asks with too. The window keeps it in `State::asking` and draws it once a frame
// after the panes; the red button gives the press back to send. Cancel, Escape and a click outside send nothing.
use crate::prw::CardAction;
use eframe::egui::Context;
use prw_ui::icons::Icon;
use prw_ui::question::{self, Answer, Question};
use prw_ui::theme;

/// The question: its title, the line that says what goes, and the press it asks about (its words and what it sends).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ask {
    pub title: String,
    pub sub: String,
    pub words: String,
    pub action: CardAction,
    /// Not drawn yet: Cancel takes the focus in its first frame only, so Tab can move off it.
    fresh: bool,
}

impl Ask {
    pub fn new(title: &str, sub: &str, words: &str, action: CardAction) -> Self {
        Ask {
            title: title.into(),
            sub: sub.into(),
            words: words.into(),
            action,
            fresh: true,
        }
    }

    /// Draws the question while one waits. The red button gives back the press to send and the question goes; Cancel,
    /// Escape and a click outside drop it and send nothing.
    pub fn show(ctx: &Context, asking: &mut Option<Ask>) -> Option<CardAction> {
        let asked = asking.as_mut()?;
        let question = Question {
            title: &asked.title,
            lines: std::slice::from_ref(&asked.sub),
            words: &asked.words,
            icon: Icon::Cross.image(theme::ICON),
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
