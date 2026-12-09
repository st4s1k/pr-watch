use prw_action::action::{Merge, Parsed};
use prw_action::wire::Args;
use prw_cli::after::MergeAfterWord;
use prw_merge::checks::Checks;
use prw_merge::waits::Waits;
use prw_types::failure::Reply;

use crate::app::App;

pub struct MergeWords<'a> {
    pub(crate) app: &'a App,
    pub(crate) args: &'a Args,
}

impl MergeWords<'_> {
    pub fn run(&self, said: Parsed<Merge>) -> Reply {
        let args = self.args;
        let mut conn = self.app.open()?;
        let mut ctx = self.app.ctx(&mut conn);
        match said? {
            Merge::Wait { pr, said } => Waits::word(
                &mut ctx,
                &pr,
                said,
                args.flag("--link"),
                args.has("--story"),
                args.flag("--after"),
            )
            .map(|line| format!("{}\n", line.trim_end())),
            Merge::Unwait(pr) => Waits::unwait(&mut ctx, &pr),
            Merge::CheckCall { pr, why } => Checks::call(&mut ctx, &pr, why),
            Merge::After { pr, key } => MergeAfterWord::run(&mut ctx, &pr, key),
        }
    }
}
