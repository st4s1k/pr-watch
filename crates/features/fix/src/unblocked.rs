use prw_core::branches::Branches;
use prw_core::git::Git;
use prw_core::log;
use prw_core::table::Who;
use prw_pr::engine::Ctx;
use prw_pr::request::PullRequest;
use prw_push::checkout::Checkout;
use prw_push::stopped::Stopped;
use prw_store::checkouts::{FIX_STOPPED, UNSAVED};
use prw_types::failure::Failure;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;

const WHY: &str = "the rebase stopped in its folder is given up";

pub struct Blocked<'a> {
    pub state_dir: &'a StateDir,
    pub git: &'a dyn Git,
    pub branches: &'a dyn Branches,
}

impl Blocked<'_> {
    pub fn send_on(&self, ctx: &mut Ctx) -> Result<(), Failure> {
        for key in PullRequest::open_keys(ctx)? {
            let Ok(pr_key) = key.parse::<PrKey>() else {
                continue;
            };
            let folder = self.state_dir.pr_worktree(&pr_key);
            if Stopped::at(&folder, self.git).is() {
                self.send_one(ctx, &key)?;
            }
        }
        Ok(())
    }

    pub fn send_one(&self, ctx: &mut Ctx, key: &str) -> Result<bool, Failure> {
        let Some(pr) = PullRequest::read(ctx, key)?.filter(blocked_at_its_start) else {
            return Ok(false);
        };
        let Ok(pr_key) = key.parse::<PrKey>() else {
            return Ok(false);
        };
        let checkout = Checkout::of(self.state_dir, self.git, self.branches);
        if checkout.run(ctx, &pr_key).is_err() {
            return Ok(false);
        }
        pr.fix_again(ctx, Who::App, WHY)?;
        log::action(&format!("{key}: {WHY}: back in Fixing"));
        Ok(true)
    }
}

fn blocked_at_its_start(pr: &PullRequest) -> bool {
    let why = &pr.kept().why;
    pr.is_your_call() && why.starts_with(FIX_STOPPED) && why.contains(UNSAVED)
}

#[cfg(test)]
#[path = "tests/unblocked.rs"]
mod tests;
