//! The words of the conflict session: `prw conflicts-solved <repo> <pr>` and `prw conflicts-call <repo> <pr> <why>`.
//! The call is parsed in prw-core (`Conflict`); here they print the answer; what they do is in prw-rebase.
use std::path::Path;

use prw_core::action::{Conflict, Parsed};
use prw_core::table::Registry;
use prw_core::wire::{usage, Args, Failure, Reply};
use prw_core::{clock, paths, settings, store};
use prw_pr::engine::Ctx;
use prw_rebase::conflict;

fn open(state_dir: &Path) -> Result<store::Connection, Failure> {
    store::open(&paths::db(state_dir)).map_err(usage)
}

/// Do one word of the conflict session. A call in a wrong shape says its line once the db is open.
pub fn run(state_dir: &Path, registry: &Registry, args: &Args, said: Parsed<Conflict>) -> Reply {
    let mut conn = open(state_dir)?;
    let mut ctx = Ctx {
        conn: &mut conn,
        reg: registry,
        now: clock::now(),
        auto_push: settings::auto_push(state_dir),
        auto_fix: settings::auto_fix(state_dir),
        auto_merge: settings::auto_merge(state_dir),
    };
    let folder = args.flag("--folder");
    match said? {
        Conflict::Solved(pr) => conflict::solved(&mut ctx, state_dir, &pr, folder),
        Conflict::Call { pr, why } => conflict::call(&mut ctx, state_dir, &pr, why, folder),
    }
}
