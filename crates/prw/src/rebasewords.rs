//! The words of the conflict session: `prw conflicts-solved <repo> <pr>` and `prw conflicts-call <repo> <pr> <why>`.
//! The call is parsed in prw-core (`Conflict`); here they print the answer; what they do is in prw-rebase.
use prw_core::action::{Conflict, Parsed};
use prw_core::wire::{Args, Reply};
use prw_rebase::conflict;

use crate::app::App;

/// Do one word of the conflict session. A call in a wrong shape says its line once the db is open.
pub fn run(app: &App, args: &Args, said: Parsed<Conflict>) -> Reply {
    let mut conn = app.open()?;
    let mut ctx = app.ctx(&mut conn);
    let state_dir = app.state_dir();
    let folder = args.flag("--folder");
    match said? {
        Conflict::Solved(pr) => conflict::solved(&mut ctx, state_dir, &pr, folder),
        Conflict::Call { pr, why } => conflict::call(&mut ctx, state_dir, &pr, why, folder),
    }
}
