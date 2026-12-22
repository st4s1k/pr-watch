use crate::mergedstate::MergedState;
use crate::prw::Prw;
use eframe::egui::Context;
use prw_ui::dialogfoot::Press;
use prw_ui::question::{self, Answer, Question};

pub struct MergedAsk;

impl MergedAsk {
    pub fn show(ctx: &Context, state: &mut MergedState, prw: &dyn Prw) {
        let Some(asked) = state.asking.as_mut() else {
            return;
        };
        let question = Question {
            title: &asked.sure.title,
            lines: &asked.sure.lines,
            yes: Press::danger(&asked.sure.yes),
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
