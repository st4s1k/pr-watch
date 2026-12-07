use prw_core::account::Account;
use prw_core::branches::Branches;
use prw_core::cli::provider::Provider;
use prw_core::git::Git;
use prw_core::log;
use prw_core::notifier::Notifier;
use prw_core::programs::Programs;
use prw_core::prreads::PrReads;
use prw_core::prwrites::PrWrites;
use prw_core::sessions::Sessions;
use prw_core::ticketboard::TicketBoard;
use prw_pr::engine::Ctx;
use prw_pr::request::PullRequest;
use prw_store::checkouts::Checkouts;
use prw_types::failure::{refused, usage, Failure};
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;

use crate::attempt::Attempt;
use crate::guards::Skip;
use crate::note::Why;
use crate::pushed::Pushed;
use crate::rebase::{By, Ran, Rebase};
use crate::result::Last;
use crate::retarget::Under;
use crate::start::Start;
use crate::turn::Turn;
use crate::unsaved::Worktree;

#[derive(Clone, Copy)]
pub struct Rebases<'a> {
    pub state_dir: &'a StateDir,
    pub git: &'a dyn Git,
    pub reads: &'a dyn PrReads,
    pub writes: &'a dyn PrWrites,
    pub branches: &'a dyn Branches,
    pub account: &'a dyn Account,
    pub sessions: &'a dyn Sessions,
    pub programs: &'a dyn Programs,
    pub claude: &'a dyn Provider,
    pub notifier: &'a dyn Notifier,
    pub jira: Option<&'a dyn TicketBoard>,
}

impl<'a> Rebases<'a> {
    pub(crate) fn worktree<'p>(&self, pr: &'p PrKey) -> Worktree<'p>
    where
        'a: 'p,
    {
        Worktree {
            state_dir: self.state_dir,
            pr,
            git: self.git,
            branches: self.branches,
        }
    }

    pub fn run(&self, ctx: &mut Ctx, key: &str, by: By) -> Result<Ran, Failure> {
        self.run_under(ctx, key, None, by)
    }

    pub fn run_under(
        &self,
        ctx: &mut Ctx,
        key: &str,
        under: Option<Under>,
        by: By,
    ) -> Result<Ran, Failure> {
        let pr = PullRequest::load(ctx, key)?;
        if !pr.is_rebasing() {
            return Err(refused(format!(
                "no rebase runs on {key}: it is {}",
                ctx.word(&pr.kept().state)
            )));
        }
        let kept = pr.into_kept();
        let picture = ctx.picture(key)?;
        if matches!(by, By::Check) && !Last::due(ctx, &picture) {
            return Ok(Ran::Waits(
                "not rebased, tried at this head and base".into(),
            ));
        }
        let built_on = Rebase::base_of(ctx, &picture)?;
        if let Some((base, _)) = &built_on {
            if let Some(under) =
                PullRequest::read(ctx, base)?.filter(|one| one.state().holds_the_branch())
            {
                return Ok(Ran::Waits(format!(
                    "{key} is built on {base}, which is {} first",
                    ctx.word(&under.kept().state).to_lowercase()
                )));
            }
        }
        let Some(_turn) = Turn::take(self.state_dir, by)? else {
            return Ok(Ran::Waits("another rebase runs".into()));
        };
        let (repo, pr) = Rebase::repo_of(self.state_dir, key, Some(self.account))?;
        let folder = self
            .worktree(&pr)
            .ensure(ctx, &repo, &picture)
            .map_err(|why| refused(why.to_string()))?;
        let rebase = Rebase {
            rebases: *self,
            repo: &repo,
            pr: &pr,
            folder: &folder,
            picture: &picture,
        };
        if let Some(skip) = Skip::before(&rebase).map_err(|why| refused(why.to_string()))? {
            return rebase.skipped(ctx, &skip);
        }
        let target = rebase.target(ctx, under, built_on.as_ref().map(|(k, _)| k.as_str()))?;
        let base = target.base.as_str();
        Checkouts::new(self.state_dir, self.git, self.branches)
            .clone_fetch(&repo, &[base])
            .map_err(usage)?;
        let upstream = format!("refs/remotes/origin/{base}");
        Start::keep_now(ctx, self.git, &folder, key, picture.head_str(), &upstream)?;
        let tried = Attempt::start(self.git, &folder, &upstream, target.since.as_deref())
            .map_err(|why| usage(why.to_string()))?;
        match tried {
            Attempt::Clean => {
                let why = match (&target.under, &built_on) {
                    (Some(one), _) if one.base_set => Why::Merged(one.number),
                    (Some(one), _) => Why::Squashed(one.number),
                    (None, Some((other, _))) => Why::Moved(
                        other
                            .parse::<PrKey>()
                            .map_or(prw_types::PrNumber::default(), |one| one.number()),
                    ),
                    (None, None) => Why::Main,
                };
                let told = Pushed {
                    why,
                    base: (base, &upstream),
                    since: target.since.as_deref(),
                };
                rebase.ended(ctx, "rebase", &kept.job, Some(&told))
            }
            Attempt::Stopped(files) => {
                log::action(&format!(
                    "{key}: the rebase stopped on {}: Conflicts with main",
                    files.join(", ")
                ));
                let answer = PullRequest::done(ctx, key, "conflict", &kept.job)?;
                Ok(Ran::Done(answer, "conflict"))
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/rebases.rs"]
mod tests;
