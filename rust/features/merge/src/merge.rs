//! Merging, owned by the app. A PR in Merging (approved, green, nothing open on its card, no wait, no change asked) is
//! merged with `gh pr merge --<method> --match-head-commit <the head it read>`: a push made since is never merged
//! unread. Never `--admin` and never GitHub's own auto-merge: the repo's rules decide. A merge GitHub refuses is kept
//! with its answer and the PR is Merge refused, for you; no answer from GitHub is tried again at the next check.
//! One merge per repo at a check (main moved: the others stay in Merging and are compared with it at the next check),
//! only inside the working hours, only in a repo this check read, only while gh posts as you.
use std::collections::HashSet;
use std::path::Path;

use prw_core::login::{self, Wrong};
use prw_core::settings;
use prw_core::wire::{refused, Failure};
use prw_core::{door, keep, log};
use prw_errors::Report;
use prw_pr::done;
use prw_pr::engine::{Ctx, PR};
use prw_pr::pictures::open_keys;

use crate::gh;

/// The note of why GitHub refused a PR's merge.
pub const REFUSED: &str = "refused";

/// How one PR's turn ended.
enum Turn {
    /// Merged: main moved, so the repo's turn is over; its other PRs are compared with the new main at the next check.
    Merged,
    /// GitHub refused it: main did not move, the next PR of the repo goes on.
    Refused,
    /// Nothing could be written there now (gh posts as another account, GitHub did not answer): the repo waits.
    Waits,
}

/// Merge the PRs in Merging, one per repo: only inside the working hours, never in a repo this check could not read
/// (`unread`: its PRs' facts are from an earlier check), only while gh posts as you.
pub fn run(ctx: &mut Ctx, state_dir: &Path, unread: &[String]) -> Result<(), Failure> {
    if !settings::working_at(state_dir, ctx.now) {
        return Ok(());
    }
    let mut over: HashSet<String> = unread.iter().cloned().collect();
    for key in open_keys(ctx)? {
        let Some(kept) = door::read(ctx.conn, PR, &key)?
            .filter(|kept| kept.state == "merging" && kept.job.starts_with("merge-"))
        else {
            continue;
        };
        let (name, _) = prw_push::split(&key)?;
        if over.contains(name) {
            continue;
        }
        let turn = one(ctx, state_dir, &key, &kept.job).unwrap_or_else(|why| {
            log::action(&format!("{key}: {}", why.line));
            Turn::Waits
        });
        if !matches!(turn, Turn::Refused) {
            over.insert(name.to_string());
        }
    }
    Ok(())
}

/// Says in Errors that gh posts as another account (a login gh could not name is not an error: the health check says
/// when gh is not logged in).
fn wrong_login(state_dir: &Path, repo: &settings::Repo, wrong: &Wrong) {
    let line = wrong.line(repo);
    log::action(&line);
    if matches!(wrong, Wrong::Other(_)) {
        let mut error = Report::new("login", "error", &line);
        error.repo = Some(repo.name.clone());
        error.fix_hint = Some("Nothing was written. Log gh in as your account.".into());
        prw_errors::report(state_dir, &error);
    }
}

fn one(ctx: &mut Ctx, state_dir: &Path, key: &str, job: &str) -> Result<Turn, Failure> {
    let picture = ctx.picture(key)?;
    let (name, number) = prw_push::split(key)?;
    let repo = settings::repo(state_dir, name)
        .ok_or_else(|| refused(format!("{name} is not a watched repo")))?;
    if let Err(wrong) = login::confirm(&repo) {
        wrong_login(state_dir, &repo, &wrong);
        return Ok(Turn::Waits);
    }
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
            Ok(Turn::Merged)
        }
        Err(failed) if gh::unanswered(&failed) => Err(refused(format!(
            "not merged, GitHub did not answer: {}",
            gh::said(&failed)
        ))),
        Err(failed) => {
            let why = gh::said(&failed);
            keep::note_put(ctx.conn, REFUSED, key, &why)?;
            log::action(&format!("{key}: not merged: {why}"));
            done::apply(ctx, key, "refused", job)?;
            Ok(Turn::Refused)
        }
    }
}
