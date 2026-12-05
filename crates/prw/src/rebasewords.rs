use prw_core::action::{Conflict, Parsed};
use prw_core::jirarest::JiraRest;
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
        let adapters = self.app.adapters();
        let folder = self.args.flag("--folder");
        match said? {
            Conflict::Solved(pr) => {
                let jira = adapters.jira().ok();
                let rebases = adapters
                    .rebases(jira.as_ref().map(|jira| jira as &dyn JiraRest))
                    .map_err(usage)?;
                ConflictJob::of(rebases).solved(&mut ctx, &pr, folder)
            }
            Conflict::Call { pr, why } => {
                let git = adapters.git_or().map_err(usage)?;
                ConflictJob::call(&mut ctx, state_dir, git, &pr, why, folder)
            }
        }
    }
}
