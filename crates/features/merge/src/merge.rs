//! Merging, owned by the app. A PR in Merging (approved, green, nothing open on its card, no wait, no change asked) is
//! merged with `gh pr merge --<method> --match-head-commit <the head it read>`: a push made since is never merged
//! unread. Never `--admin` and never GitHub's own auto-merge: the repo's rules decide. A merge GitHub refuses is kept
//! with its answer and the PR is Merge refused: tried again once per head at the next ready check, then yours; no answer
//! from GitHub is tried again at the next check and counts no try.
//! One merge per repo at a check (main moved: the others stay in Merging and are compared with it at the next check),
//! only inside the working hours, only in a repo this check read, only while gh posts as you.
use prw_core::config::Settings;
use std::collections::HashSet;

use prw_core::github::{Github, Wrote};
use prw_core::log;
use prw_core::prkey::PrKey;
use prw_core::table::Who;
use prw_core::wire::{refused, Failure};
use prw_pr::engine::Ctx;
use prw_pr::refusal::Refusal;
use prw_pr::request::PullRequest;

/// How one PR's turn ended.
enum Turn {
    /// Merged: main moved, so the repo's turn is over; its other PRs are compared with the new main at the next check.
    Merged,
    /// GitHub refused it: main did not move, the next PR of the repo goes on.
    Refused,
    /// Nothing could be written there now (gh posts as another account, GitHub did not answer): the repo waits.
    Waits,
}

/// The merge of the PRs in Merging.
pub struct Merge;

impl Merge {
    /// Merge the PRs in Merging, one per repo: only inside the working hours, never in a repo this check could not read
    /// (`unread`: its PRs' facts are from an earlier check), only while gh posts as you.
    pub fn run(ctx: &mut Ctx, unread: &[String]) -> Result<(), Failure> {
        if !Settings::of(ctx.state_dir).working_at(ctx.now) {
            return Ok(());
        }
        let mut over: HashSet<String> = unread.iter().cloned().collect();
        for key in PullRequest::open_keys(ctx)? {
            let Some(kept) = PullRequest::read(ctx, &key)?
                .filter(PullRequest::is_merging)
                .map(PullRequest::into_kept)
            else {
                continue;
            };
            let pr_key: PrKey = key.parse()?;
            let name = pr_key.repo();
            if over.contains(name) {
                continue;
            }
            let turn = Self::one(ctx, &key, &kept.job).unwrap_or_else(|why| {
                log::action(&format!("{key}: {}", why.line));
                Turn::Waits
            });
            if !matches!(turn, Turn::Refused) {
                over.insert(name.to_string());
            }
        }
        Ok(())
    }

    /// The press "Try the merge again": a PR in Merge refused goes to Merging; the next check merges it. `(ok,
    /// message)` in the toast's words.
    pub fn again(ctx: &mut Ctx, key: &str) -> (bool, String) {
        let toast = key
            .parse::<PrKey>()
            .map_or(key.to_string(), |pr| pr.shown());
        let moved = PullRequest::load(ctx, key).and_then(|pr| {
            if pr.is_merge_refused() {
                pr.merge_again(ctx, Who::You, "Try the merge again")
                    .map(|_| true)
            } else {
                Ok(false)
            }
        });
        match moved {
            Ok(true) => (true, format!("{toast}: tried again at the next check")),
            Ok(false) => (false, format!("{toast}: no refused merge waits for you")),
            Err(why) => (false, format!("{toast}: {}", why.line)),
        }
    }

    fn one(ctx: &mut Ctx, key: &str, job: &str) -> Result<Turn, Failure> {
        let picture = ctx.picture(key)?;
        let pr_key: PrKey = key.parse()?;
        let (name, number) = (pr_key.repo(), pr_key.number());
        let settings = Settings::of(ctx.state_dir);
        let repo = settings
            .repo(name)
            .ok_or_else(|| refused(format!("{name} is not a watched repo")))?;
        if !(prw_errors::Login {
            state_dir: ctx.state_dir,
            repo: &repo,
        })
        .confirmed()
        {
            return Ok(Turn::Waits);
        }
        let method = settings.merge_method();
        let github = Github::find().map_err(|e| refused(e.to_string()))?;
        let pr = github.pr(&repo, number);
        match pr.merge(method, &picture.head) {
            Wrote::Done(_) | Wrote::Already => {
                Refusal::forget(ctx.conn, key)?;
                log::action(&format!("{key}: merged #{number} · {method}"));
                if let Err(why) = pr.fold_notes_after_merge() {
                    log::action(&format!("{key}: old notes not hidden: {why}"));
                }
                PullRequest::done(ctx, key, "merged", job)?;
                Ok(Turn::Merged)
            }
            Wrote::Unsure(why) | Wrote::Unreached(why) => {
                Err(refused(format!("not merged, GitHub did not answer: {why}")))
            }
            Wrote::Refused(why) => {
                Refusal::count(ctx.conn, key, &picture.head, &why.to_string())?;
                log::action(&format!("{key}: not merged: {why}"));
                PullRequest::done(ctx, key, "refused", job)?;
                Ok(Turn::Refused)
            }
        }
    }
}
