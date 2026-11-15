//! The words of the conflict session: `prw conflicts-solved <repo> <pr>` and `prw conflicts-call <repo> <pr> <why>`.
//! The call is parsed in prw-core (`Conflict`); here they print the answer; what they do is in prw-rebase.
use prw_core::action::{Conflict, Parsed};
use prw_core::wire::{Args, Reply};
use prw_rebase::conflict::ConflictJob;

use crate::app::App;

pub struct RebaseWords<'a> {
    pub(crate) app: &'a App,
    pub(crate) args: &'a Args,
}

impl RebaseWords<'_> {
    /// Do one word of the conflict session. A call in a wrong shape says its line once the db is open.
    pub fn run(&self, said: Parsed<Conflict>) -> Reply {
        let mut conn = self.app.open()?;
        let mut ctx = self.app.ctx(&mut conn);
        let state_dir = self.app.state_dir();
        let folder = self.args.flag("--folder");
        match said? {
            Conflict::Solved(pr) => ConflictJob::solved(&mut ctx, state_dir, &pr, folder),
            Conflict::Call { pr, why } => ConflictJob::call(&mut ctx, state_dir, &pr, why, folder),
        }
    }
}
