use prw_core::git::Git;
use prw_core::githost::GitHost;
use prw_core::log;
use prw_core::table::Who;
use prw_pr::engine::Ctx;
use prw_pr::request::PullRequest;
use prw_push::checkout::Checkout;
use prw_push::stopped::Stopped;
use prw_store::checkouts::{Checkouts, Leftovers, FIX_STOPPED, REBASE_STOPPED, UNSAVED};
use prw_types::failure::Failure;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;

const WHY: &str = "the rebase stopped in its folder is given up";
const CLEAN: &str = "the leftover files are gone";

enum BlockedKind {
    Fix,
    Rebase,
}

impl BlockedKind {
    fn of(pr: &PullRequest) -> Option<Self> {
        if !pr.is_your_call() {
            return None;
        }
        let why = &pr.kept().why;
        if !why.contains(UNSAVED) {
            return None;
        }
        if why.starts_with(FIX_STOPPED) {
            Some(Self::Fix)
        } else if why.starts_with(REBASE_STOPPED) {
            Some(Self::Rebase)
        } else {
            None
        }
    }

    fn scope(&self) -> Leftovers {
        match self {
            Self::Fix => Leftovers::OffHead,
            Self::Rebase => Leftovers::AnyHead,
        }
    }
}

pub struct Blocked<'a> {
    pub state_dir: &'a StateDir,
    pub git: &'a dyn Git,
    pub branches: &'a dyn GitHost,
}

impl Blocked<'_> {
    pub fn send_on(&self, ctx: &mut Ctx) -> Result<(), Failure> {
        for key in PullRequest::free_keys(ctx)? {
            let Ok(pr_key) = key.parse::<PrKey>() else {
                continue;
            };
            let Some(pr) = PullRequest::read(ctx, &key)? else {
                continue;
            };
            let Some(kind) = BlockedKind::of(&pr) else {
                continue;
            };
            let folder = self.state_dir.pr_worktree(&pr_key);
            if Stopped::at(&folder, self.git).is() {
                if matches!(kind, BlockedKind::Fix) {
                    self.send_one(ctx, &key)?;
                }
                continue;
            }
            if Checkout::session_in(ctx, &folder)?.is_some() {
                continue;
            }
            let head = ctx.picture(&key).ok().and_then(|picture| picture.head);
            let checkouts = Checkouts::new(self.state_dir, self.git, self.branches);
            let Ok(files) = checkouts.leftovers_checked(&pr_key, head.as_ref(), kind.scope())
            else {
                continue;
            };
            if !files.is_empty() {
                continue;
            }
            match kind {
                BlockedKind::Fix => {
                    let checkout = Checkout::of(self.state_dir, self.git, self.branches);
                    if checkout.run(ctx, &pr_key).is_err() {
                        continue;
                    }
                    pr.fix_again(ctx, Who::App, CLEAN)?;
                    log::action(&format!("{key}: {CLEAN}: back in Fixing"));
                }
                BlockedKind::Rebase => {
                    pr.fall_behind(ctx, Who::App, CLEAN)?;
                    log::action(&format!("{key}: {CLEAN}: back in Behind main"));
                }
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
