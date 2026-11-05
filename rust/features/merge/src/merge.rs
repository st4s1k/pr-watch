//! Merging, owned by the app. A PR in Merging (approved, green, nothing open on its card, no wait, no change asked) is
//! merged with `gh pr merge --<method> --match-head-commit <the head it read>`: a push made since is never merged
//! unread. Never `--admin` and never GitHub's own auto-merge: the repo's rules decide. A merge GitHub refuses is kept
//! with its answer and the PR is Merge refused, for you; no answer from GitHub is tried again at the next check.
use std::path::Path;

use prw_core::settings;
use prw_core::wire::{refused, Failure};
use prw_core::{door, keep, log};
use prw_pr::done;
use prw_pr::engine::{Ctx, PR};
use prw_pr::pictures::open_keys;

use crate::gh;

/// The note of why GitHub refused a PR's merge.
pub const REFUSED: &str = "refused";

/// Merge each PR in Merging.
pub fn run(ctx: &mut Ctx, state_dir: &Path) -> Result<(), Failure> {
    for key in open_keys(ctx)? {
        let Some(kept) = door::read(ctx.conn, PR, &key)?
            .filter(|kept| kept.state == "merging" && kept.job.starts_with("merge-"))
        else {
            continue;
        };
        if let Err(why) = one(ctx, state_dir, &key, &kept.job) {
            log::action(&format!("{key}: {}", why.line));
        }
    }
    Ok(())
}

fn one(ctx: &mut Ctx, state_dir: &Path, key: &str, job: &str) -> Result<(), Failure> {
    let picture = ctx.picture(key)?;
    let (name, number) = prw_push::split(key)?;
    let repo = settings::repo(state_dir, name)
        .ok_or_else(|| refused(format!("{name} is not a watched repo")))?;
    let how = format!("--{}", settings::merge_method(state_dir));
    let args = [
        "pr",
        "merge",
        &number.to_string(),
        "-R",
        &repo.repo,
        &how,
        "--match-head-commit",
        &picture.head,
    ];
    match gh::call(&repo, &args) {
        Ok(_) => {
            keep::note_del(ctx.conn, REFUSED, key)?;
            log::action(&format!(
                "{key}: merged #{number} · {}",
                how.trim_start_matches('-')
            ));
            if let Err(why) = prw_push::hide::after_merge(&repo, number) {
                log::action(&format!("{key}: old notes not hidden: {why}"));
            }
            done::apply(ctx, key, "merged", job)?;
        }
        Err(failed) if gh::unanswered(&failed) => {
            return Err(refused(format!(
                "not merged, GitHub did not answer: {}",
                gh::said(&failed)
            )));
        }
        Err(failed) => {
            let why = gh::said(&failed);
            keep::note_put(ctx.conn, REFUSED, key, &why)?;
            log::action(&format!("{key}: not merged: {why}"));
            done::apply(ctx, key, "refused", job)?;
        }
    }
    Ok(())
}
