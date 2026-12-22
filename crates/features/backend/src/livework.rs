use std::sync::Arc;

use prw_core::config::Settings;
use prw_merge::checks::CheckSession;
use prw_pr::engine::Ctx;
use prw_store::prjob::PrWork;
use prw_types::failure::{usage, Failure};
use prw_types::statedir::StateDir;

use crate::checker::Checker;
use crate::parts::BackendParts;
use crate::prjobs::JobWork;

pub(crate) struct LiveWork {
    pub(crate) state_dir: StateDir,
    pub(crate) parts: Arc<dyn BackendParts>,
}

impl JobWork for LiveWork {
    fn run(&self, key: &str, work: PrWork) -> Result<(), Failure> {
        let (dir, parts) = (&self.state_dir, &*self.parts);
        let mut conn = Checker::open_private(dir)?;
        let registry = Checker::default_registry();
        let ctx = &mut Ctx::new(&mut conn, &registry, dir, &Settings::of(dir));
        match work {
            PrWork::Push => parts.pushes().one(ctx, key),
            PrWork::Rebase | PrWork::Conflict | PrWork::ConflictPush => {
                let rebases = parts.rebases(dir).map_err(usage)?;
                prw_rebase::Act::one(ctx, rebases, key)
            }
            PrWork::Fix => {
                let fixes = parts.fixes(dir, parts.jira()).map_err(usage)?;
                prw_fix::Act::one(ctx, fixes, key)
            }
            PrWork::Review { resuming } => {
                prw_reviews::Act::one(ctx, &parts.reviews(dir), key, resuming)
            }
            PrWork::Check => (CheckSession { key }).one(ctx, parts.merge().as_ref()),
        }
    }
}
