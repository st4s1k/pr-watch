//! The words of what a PR needs to merge: `prw wait`, `prw unwait` (the marks that hold the merge) and the check
//! session's `prw check-call` (`prw check-staged` is `prw fixes-staged`, said for its job). The call is parsed in
//! prw-core (`Merge`); here they print the answer; what they do is in prw-merge.
use prw_core::action::{Merge, Parsed};
use prw_core::wire::{Args, Reply};
use prw_merge::checks::Checks;
use prw_merge::waits::Waits;

use crate::app::App;

pub struct MergeWords<'a> {
    pub(crate) app: &'a App,
    pub(crate) args: &'a Args,
}

impl MergeWords<'_> {
    /// Do one word of what a PR needs to merge. A call in a wrong shape says its line once the db is open.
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
        }
    }
}
