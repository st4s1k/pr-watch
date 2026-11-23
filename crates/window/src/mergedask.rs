// The questions the Merged lists ask before they delete a branch on GitHub (DECISIONS "Every dangerous action asks first"):
// Delete branch asks "Delete <branch> on GitHub?" with the commits pushed after the merge, and Delete merged branches… lists
// each branch it deletes and each it keeps, with why. Cancel is focused; Escape, a click outside and Cancel send nothing.
use crate::mergedstate::MergedState;
use crate::prw::Prw;
use eframe::egui::Context;
use prw_ui::icons::Icon;
use prw_ui::question::{self, Answer, Question};
use prw_ui::theme;

/// The question over the window while one waits.
pub struct MergedAsk;

impl MergedAsk {
    /// Draws the question while one waits. The red button sends its press and the question goes; Cancel, Escape and a click
    /// outside drop it and send nothing.
    pub fn show(ctx: &Context, state: &mut MergedState, prw: &dyn Prw) {
        let Some(asked) = state.asking.as_mut() else {
            return;
        };
        let question = Question {
            title: &asked.sure.title,
            lines: &asked.sure.lines,
            words: &asked.sure.yes,
            icon: Icon::Cross.image(theme::ICON),
        };
        let answer = question::show(ctx, question, asked.fresh);
        asked.fresh = false;
        match answer {
            Answer::Yes => state.yes(prw),
            Answer::No => state.no(),
            Answer::Waiting => {}
        }
    }
}
