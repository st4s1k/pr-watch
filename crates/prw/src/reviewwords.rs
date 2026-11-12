//! The words of the review queue: `prw review-now <repo> <pr>`, `prw review-stop <repo> <pr>` and `prw queue-order
//! [<repo>#<pr> ... | --auto]`. The call is parsed in prw-core (`ReviewQueue`). They say what the page's presses say,
//! in one line; what they do is in prw-reviews.
use std::path::Path;

use prw_core::action::{Parsed, ReviewQueue};
use prw_core::table::Registry;
use prw_core::wire::{refused, usage, Reply};
use prw_core::{clock, paths, settings, store};
use prw_pr::engine::Ctx;
use prw_reviews::press::{self, Said};

fn line(said: Said) -> Reply {
    if said.ok {
        Ok(format!("{}\n", said.message))
    } else {
        Err(refused(said.message))
    }
}

/// Do one word of the review queue. A call in a wrong shape says its line once the db is open.
pub fn run(state_dir: &Path, registry: &Registry, said: Parsed<ReviewQueue>) -> Reply {
    let mut conn = store::open(&paths::db(state_dir)).map_err(usage)?;
    let mut ctx = Ctx {
        conn: &mut conn,
        reg: registry,
        now: clock::now(),
        auto_push: settings::auto_push(state_dir),
        auto_fix: settings::auto_fix(state_dir),
        auto_merge: settings::auto_merge(state_dir),
    };
    match said? {
        ReviewQueue::Now(pr) => line(press::now(&mut ctx, state_dir, &pr)),
        ReviewQueue::Stop(pr) => line(press::stop(&mut ctx, state_dir, &pr)),
        ReviewQueue::Reset => line(press::order(&mut ctx, state_dir, &[], true, None)),
        ReviewQueue::Listed => Ok(press::listed(&ctx, state_dir)
            .iter()
            .map(|key| format!("{key}\n"))
            .collect()),
        ReviewQueue::Order(keys) => line(press::order(&mut ctx, state_dir, keys, false, None)),
    }
}
