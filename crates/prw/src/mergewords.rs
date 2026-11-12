//! The words of what a PR needs to merge: `prw wait`, `prw unwait` (the marks that hold the merge) and the check
//! session's `prw check-call` (`prw check-staged` is `prw fixes-staged`, said for its job). They parse the call and
//! print the answer; what they do is in prw-merge.
use std::path::Path;

use prw_core::action::Word;
use prw_core::prkey::PrKey;
use prw_core::table::Registry;
use prw_core::wire::{usage, Args, Failure, Reply};
use prw_core::{clock, paths, settings, store};
use prw_merge::{checks, waits};
use prw_pr::engine::Ctx;
use prw_push::number;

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
    match (word, words) {
        (Word::Wait, [repo, pr, said @ ..]) => {
            let flags = (
                args.flag("--link"),
                args.has("--story"),
                args.flag("--after"),
            );
            waits::word(&mut ctx, &PrKey::new(*repo, number(pr)?), said, flags)
                .map(|line| format!("{}\n", line.trim_end()))
        }
        (Word::Unwait, [repo, pr]) => waits::unwait(&mut ctx, &PrKey::new(*repo, number(pr)?)),
        (Word::CheckCall, [repo, pr, why]) => {
            checks::call(&mut ctx, &PrKey::new(*repo, number(pr)?), why)
        }
        _ => Err(usage(format!(
            "that is not how prw {word} is written: see prw guard words fix"
        ))),
    }
}
