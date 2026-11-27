use prw_core::checkouts::{FIX_STOPPED, UNSAVED};
use prw_core::gitcli::GitCli;
use prw_core::github::Github;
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

pub struct Blocked<'a> {
    pub state_dir: &'a StateDir,
}

impl Blocked<'_> {
    pub fn send_on(&self, ctx: &mut Ctx) -> Result<(), Failure> {
        let Ok(git) = GitCli::find() else {
            return Ok(());
        };
        for key in PullRequest::open_keys(ctx)? {
            let Ok(pr_key) = key.parse::<PrKey>() else {
                continue;
            };
            let folder = self.state_dir.pr_worktree(&pr_key);
            if Stopped::at(&folder, &git).is() {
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
        let (Ok(git), Ok(github)) = (GitCli::find(), Github::find()) else {
            return Ok(false);
        };
        let checkout = Checkout::of(self.state_dir, &git, &github);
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
