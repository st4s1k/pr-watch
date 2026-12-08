use prw_core::account::Account;
use prw_core::branches::Branches;
use prw_core::config::Settings;
use prw_core::filelock::FileLock;
use prw_store::checkouts::Checkouts;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use std::path::Path;

use prw_core::check::Round;
use prw_core::git::Git;
use prw_core::log;
use prw_core::programs::Programs;
use prw_core::prreads::PrReads;
use prw_core::prwrites::PrWrites;
use prw_core::sessions::Sessions;
use prw_core::ticketboard::TicketBoard;
use prw_pr::engine::Ctx;
use prw_pr::request::PullRequest;
use prw_sessions::record::Record;
use prw_store::keep;
use prw_types::failure::usage;

use crate::note::PushNote;
use crate::post::Post;
use crate::push::Push;
use crate::reply::ReplyDraft;

pub struct Act<'a> {
    pub git: Option<&'a dyn Git>,
    pub reads: Option<&'a dyn PrReads>,
    pub writes: Option<&'a dyn PrWrites>,
    pub branches: Option<&'a dyn Branches>,
    pub account: Option<&'a dyn Account>,
    pub sessions: &'a dyn Sessions,
    pub programs: &'a dyn Programs,
    pub jira: Option<&'a dyn TicketBoard>,
}

impl Act<'_> {
    pub fn run(&self, round: &mut Round) {
        let (Some(git), Some(reads), Some(writes), Some(branches)) =
            (self.git, self.reads, self.writes, self.branches)
        else {
            return;
        };
        let post = Post::of(writes, reads).with_account(self.account);
        let push = Push::of(
            git,
            writes,
            reads,
            branches,
            self.sessions,
            self.programs,
            self.jira,
        )
        .with_account(self.account);
        let (state_dir, repos) = (round.state_dir, round.repos);
        let checkouts = Checkouts::new(state_dir, git, branches);
        let ctx = &mut Ctx::of(round);
        if let Err(why) = PullRequest::sweep_unsent(ctx)
            .and_then(|()| Self::pushes(ctx, state_dir, &push))
            .and_then(|()| Self::stuck(ctx, state_dir))
            .and_then(|()| Self::notes(ctx, state_dir, repos, post))
            .and_then(|()| ReplyDraft::not_changed_due(ctx, state_dir))
            .and_then(|()| Self::replies(ctx, state_dir, repos, post))
        {
            log::action(&format!("push: {}", why.line));
        }
        Self::worktrees(ctx, state_dir, &checkouts);
    }

    fn pushes(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        push: &Push,
    ) -> Result<(), prw_types::failure::Failure> {
        for key in PullRequest::open_keys(ctx)? {
            let Some(_turn) = FileLock::try_take(&state_dir.push_lock())
                .map_err(|why| usage(format!("push: {why}")))?
            else {
                continue;
            };
            let Some(pr) = PullRequest::read(ctx, &key)? else {
                continue;
            };
            if pr.is_pushing() {
                match push.held(ctx, state_dir, &key) {
                    Ok(Some(why)) => {
                        log::action(&format!("{key}: the push waits: {why}"));
                        continue;
                    }
                    Ok(None) => {}
                    Err(why) => {
                        log::action(&why.line);
                        continue;
                    }
                }
                match push.run(ctx, state_dir, &key, &pr.kept().job) {
                    Ok((outcome, _)) => log::action(&format!("{key}: {}", outcome.word())),
                    Err(why) => log::action(&why.line),
                }
            }
        }
        Ok(())
    }

    fn stuck(ctx: &Ctx, state_dir: &StateDir) -> Result<(), prw_types::failure::Failure> {
        let settings = Settings::of(state_dir);
        keep::Replies::on(ctx.conn).stuck(ctx.reg, ctx.now, &settings)
    }

    fn notes(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        repos: &[prw_types::settings::Repo],
        post: Post,
    ) -> Result<(), prw_types::failure::Failure> {
        let settings = Settings::of(state_dir);
        for key in keep::Replies::on(ctx.conn).notes_due()? {
            if let Some(repo) = key
                .parse::<PrKey>()
                .ok()
                .and_then(|pr| pr.repo_name())
                .and_then(|name| {
                    repos
                        .iter()
                        .find(|repo| repo.name == name)
                        .cloned()
                        .or_else(|| settings.repo(&name))
                })
            {
                PushNote { post }.post_kept(ctx, &repo, &key);
            }
        }
        Ok(())
    }

    fn replies(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        repos: &[prw_types::settings::Repo],
        post: Post,
    ) -> Result<(), prw_types::failure::Failure> {
        let settings = Settings::of(state_dir);
        for key in keep::Replies::on(ctx.conn).keys_due()? {
            if let Some(repo) = key
                .parse::<PrKey>()
                .ok()
                .and_then(|pr| pr.repo_name())
                .and_then(|name| {
                    repos
                        .iter()
                        .find(|repo| repo.name == name)
                        .cloned()
                        .or_else(|| settings.repo(&name))
                })
            {
                post.due(ctx, &repo, &key);
            }
        }
        Ok(())
    }

    fn worktrees(ctx: &Ctx, state_dir: &StateDir, checkouts: &Checkouts) {
        let busy: Vec<String> = Record::live(ctx.conn)
            .unwrap_or_default()
            .into_iter()
            .map(|session| session.folder)
            .collect();
        let settings = Settings::of(state_dir);
        for (name, number, folder) in checkouts.all() {
            let pr_key = PrKey::new(name.clone(), number);
            let key = pr_key.to_string();
            let ended = PullRequest::read(ctx, &key)
                .ok()
                .flatten()
                .is_some_and(|pr| !pr.is_open());
            let used = busy
                .iter()
                .any(|at| !at.is_empty() && Path::new(at).starts_with(&folder));
            let Some(repo) = settings.repo(&name) else {
                continue;
            };
            if ended && !used {
                match checkouts.remove(&repo, &pr_key) {
                    Ok(()) => log::action(&format!("{key}: its worktree is removed")),
                    Err(why) => log::action(&format!("{key}: {why}")),
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/act.rs"]
mod tests;
