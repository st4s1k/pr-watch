//! The words of what a PR needs to merge: `prw wait`, `prw unwait` (the marks that hold the merge) and the check
//! session's `prw check-call` (`prw check-staged` is `prw fixes-staged`, said for its job). The call is parsed in
//! prw-core (`Merge`); here they print the answer; what they do is in prw-merge.
use std::path::Path;

use prw_core::action::{Merge, Parsed};
use prw_core::table::Registry;
use prw_core::wire::{usage, Args, Failure, Reply};
use prw_core::{clock, paths, settings, store};
use prw_merge::{checks, waits};
use prw_pr::engine::Ctx;

fn open(state_dir: &Path) -> Result<store::Connection, Failure> {
    store::open(&paths::db(state_dir)).map_err(usage)
}

/// Do one word of what a PR needs to merge. A call in a wrong shape says its line once the db is open.
pub fn run(state_dir: &Path, registry: &Registry, args: &Args, said: Parsed<Merge>) -> Reply {
    let mut conn = open(state_dir)?;
    let mut ctx = Ctx {
        conn: &mut conn,
        reg: registry,
        now: clock::now(),
        auto_push: settings::auto_push(state_dir),
        auto_fix: settings::auto_fix(state_dir),
        auto_merge: settings::auto_merge(state_dir),
    };
    match said? {
        Merge::Wait { pr, said } => {
            let flags = (
                args.flag("--link"),
                args.has("--story"),
                args.flag("--after"),
            );
            waits::word(&mut ctx, &pr, said, flags).map(|line| format!("{}\n", line.trim_end()))
        }
        Merge::Unwait(pr) => waits::unwait(&mut ctx, &pr),
        Merge::CheckCall { pr, why } => checks::call(&mut ctx, &pr, why),
    }
}
