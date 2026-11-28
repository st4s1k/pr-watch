use prw_core::action::{Conflict, Parsed};
use prw_core::gitcli::GitCli;
use prw_core::github::Github;
use prw_core::wire::{usage, Args, Reply};
use prw_rebase::conflict::ConflictJob;

use crate::app::App;

pub struct RebaseWords<'a> {
    pub(crate) app: &'a App,
    pub(crate) args: &'a Args,
}

impl RebaseWords<'_> {
    pub fn run(&self, said: Parsed<Conflict>) -> Reply {
        let mut conn = self.app.open()?;
        let mut ctx = self.app.ctx(&mut conn);
        let state_dir = self.app.state_dir();
        let folder = self.args.flag("--folder");
        match said? {
            Conflict::Solved(pr) => {
                let git = GitCli::find().map_err(usage)?;
                let github = Github::find().map_err(usage)?;
                ConflictJob::of(state_dir, &git, &github).solved(&mut ctx, &pr, folder)
            }
            Conflict::Call { pr, why } => {
                let git = GitCli::find().map_err(usage)?;
                ConflictJob::call(&mut ctx, state_dir, &git, &pr, why, folder)
            }
        }
    }
}
