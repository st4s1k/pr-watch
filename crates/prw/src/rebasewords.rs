//! The words of the conflict session: `prw conflicts-solved <repo> <pr>` and `prw conflicts-call <repo> <pr> <why>`.
//! They parse the call and print the answer; what they do is in prw-rebase.
use std::path::Path;

use prw_core::action::Word;
use prw_core::prkey::PrKey;
use prw_core::table::Registry;
use prw_core::wire::{usage, Args, Failure, Reply};
use prw_core::{clock, paths, settings, store};
use prw_pr::engine::Ctx;
use prw_push::number;
use prw_rebase::conflict;

fn open(state_dir: &Path) -> Result<store::Connection, Failure> {
    store::open(&paths::db(state_dir)).map_err(usage)
}

pub fn run(
    state_dir: &Path,
    registry: &Registry,
    args: &Args,
    word: Word,
    words: &[&str],
) -> Reply {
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
    match (word, words) {
        (Word::ConflictsSolved, [repo, pr]) => {
            conflict::solved(&mut ctx, state_dir, &PrKey::new(*repo, number(pr)?), folder)
        }
        (Word::ConflictsCall, [repo, pr, why]) => conflict::call(
            &mut ctx,
            state_dir,
            &PrKey::new(*repo, number(pr)?),
            why,
            folder,
        ),
        _ => Err(usage(format!(
            "that is not how prw {word} is written: see prw guard words conflict"
        ))),
    }
}
