//! A PR in Your call because its fix session did not start on "unsaved changes" that were a rebase stopped in its
//! folder is sent on by the app at the next check: the checkout gives the rebase up and the PR is back in Fixing, a
//! new fix job with its own count of starts. A live session that keeps the rebase, or real leftover files under it,
//! leave the PR in Your call for Keep or Set aside.

use prw_core::checkouts::{Checkouts, FIX_STOPPED, UNSAVED};
use prw_core::log;
use prw_core::prkey::PrKey;
use prw_core::statedir::StateDir;
use prw_core::table::Who;
use prw_core::wire::Failure;
use prw_pr::engine::Ctx;
use prw_pr::request::PullRequest;
use prw_push::checkout::Checkout;
use prw_push::stopped::Stopped;

const WHY: &str = "the rebase stopped in its folder is given up";

/// The PRs whose fix start a stopped rebase blocked, with the state folder their worktrees are in.
pub struct Blocked<'a> {
    pub state_dir: &'a StateDir,
}

impl Blocked<'_> {
    /// Each one whose stopped rebase the checkout gives up goes back to Fixing; the others stay.
    pub fn send_on(&self, ctx: &mut Ctx) -> Result<(), Failure> {
        for key in PullRequest::open_keys(ctx)? {
            let Ok(pr_key) = key.parse::<PrKey>() else {
                continue;
            };
            if Stopped(&Checkouts::new(self.state_dir).pr_worktree(&pr_key)).is() {
                self.send_one(ctx, &key)?;
            }
        }
        Ok(())
    }

    /// The PR goes back to Fixing when its fix start was blocked and its checkout is ready now, as when the watch
    /// gave the stopped rebase up. True when it went.
    pub fn send_one(&self, ctx: &mut Ctx, key: &str) -> Result<bool, Failure> {
        let Some(pr) = PullRequest::read(ctx, key)?.filter(blocked_at_its_start) else {
            return Ok(false);
        };
        let Ok(pr_key) = key.parse::<PrKey>() else {
            return Ok(false);
        };
        if Checkout::run(ctx, self.state_dir, &pr_key).is_err() {
            return Ok(false);
        }
        pr.fix_again(ctx, Who::App, WHY)?;
        log::action(&format!("{key}: {WHY}: back in Fixing"));
        Ok(true)
    }
}

/// True for a PR in Your call after fix starts that failed on unsaved changes.
fn blocked_at_its_start(pr: &PullRequest) -> bool {
    let why = &pr.kept().why;
    pr.is_your_call() && why.starts_with(FIX_STOPPED) && why.contains(UNSAVED)
}
