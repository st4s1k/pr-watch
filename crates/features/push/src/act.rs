use prw_core::config::Settings;
use prw_core::filelock::FileLock;
use prw_core::githost::GitHost;
use prw_store::checkouts::Checkouts;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use std::path::Path;

use prw_core::git::Git;
use prw_core::log;
use prw_core::programs::Programs;
use prw_core::sessions::Sessions;
use prw_core::ticketboard::TicketBoard;
use prw_pr::engine::Ctx;
use prw_pr::request::PullRequest;
use prw_sessions::record::Record;
use prw_store::check::Round;
use prw_store::keep;
use prw_store::prjob::PrWork;
use prw_types::failure::{usage, Failure};

use crate::note::PushNote;
use crate::post::Post;
use crate::push::Push;
use crate::reply::ReplyDraft;
use crate::settleword::{SessionsHear, SettleWord};

pub struct Act<'a> {
    pub git: Option<&'a dyn Git>,
    pub reads: Option<&'a dyn GitHost>,
    pub writes: Option<&'a dyn GitHost>,
    pub branches: Option<&'a dyn GitHost>,
    pub account: Option<&'a dyn GitHost>,
    pub sessions: &'a dyn Sessions,
    pub programs: &'a dyn Programs,
    pub jira: Option<&'a dyn TicketBoard>,
}

impl Act<'_> {
    pub fn run(&self, round: &mut Round) {
        let (Some(git), Some(reads), Some(writes), Some(branches), Some(push)) = (
            self.git,
            self.reads,
            self.writes,
            self.branches,
            self.push(),
        ) else {
            return;
        };
        let post = Post::of(writes, reads).with_account(self.account);
        let (state_dir, repos) = (round.state_dir, round.repos);
        let checkouts = Checkouts::new(state_dir, git, branches);
        let ctx = &mut Ctx::of(round);
        if let Err(why) = PullRequest::sweep_unsent(ctx)
            .and_then(|()| Self::pushes(ctx, state_dir, &push))
            .and_then(|()| Self::stuck(ctx, state_dir))
            .and_then(|()| self.held_words(ctx, state_dir, git))
            .and_then(|()| Self::notes(ctx, state_dir, repos, post))
            .and_then(|()| ReplyDraft::not_changed_due(ctx, state_dir))
            .and_then(|()| self.replies(ctx, state_dir, repos, git, post))
        {
            log::action(&format!("push: {}", why.line));
        }
        Self::worktrees(ctx, state_dir, &checkouts);
    }

    fn pushes(ctx: &mut Ctx, state_dir: &StateDir, push: &Push) -> Result<(), Failure> {
        for key in PullRequest::free_keys(ctx)? {
            if ctx.reg.hands_over() {
                if Self::ready(ctx, state_dir, push, &key)?.is_some() {
                    PullRequest::handed_over(ctx, &key, PrWork::Push);
                }
                continue;
            }
            let Some(_turn) = FileLock::try_take(&state_dir.push_lock())
                .map_err(|why| usage(format!("push: {why}")))?
            else {
                continue;
            };
            Self::send(ctx, state_dir, push, &key)?;
        }
        Ok(())
    }

    fn held_words(
        &self,
        ctx: &mut Ctx,
        state_dir: &StateDir,
        git: &dyn Git,
    ) -> Result<(), Failure> {
        let hears = SessionsHear::of(state_dir, self.sessions, self.programs, self.jira, git);
        let settle = SettleWord { hears: &hears };
        for key in PullRequest::free_keys(ctx)? {
            settle.resend(ctx.conn, &key);
        }
        Ok(())
    }

    fn ready(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        push: &Push,
        key: &str,
    ) -> Result<Option<String>, Failure> {
        let Some(pr) = PullRequest::read(ctx, key)?.filter(PullRequest::is_pushing) else {
            return Ok(None);
        };
        match push.held(ctx, state_dir, key) {
            Ok(None) => return Ok(Some(pr.into_kept().job)),
            Ok(Some(why)) => log::action(&format!("{key}: the push waits: {why}")),
            Err(why) => log::action(&why.line),
        }
        Ok(None)
    }

    fn send(ctx: &mut Ctx, state_dir: &StateDir, push: &Push, key: &str) -> Result<(), Failure> {
        let Some(job) = Self::ready(ctx, state_dir, push, key)? else {
            return Ok(());
        };
        match push.run(ctx, state_dir, key, &job) {
            Ok((outcome, _)) => log::action(&format!("{key}: {}", outcome.word())),
            Err(why) => log::action(&why.line),
        }
        Ok(())
    }

    pub fn one(&self, ctx: &mut Ctx, key: &str) -> Result<(), Failure> {
        let Some(push) = self.push() else {
            return Ok(());
        };
        let state_dir = ctx.state_dir;
        let _turn =
            FileLock::wait(&state_dir.push_lock()).map_err(|why| usage(format!("push: {why}")))?;
        Self::send(ctx, state_dir, &push, key)
    }

    fn push(&self) -> Option<Push<'_>> {
        Some(
            Push::of(
                self.git?,
                self.writes?,
                self.reads?,
                self.branches?,
                self.sessions,
                self.programs,
                self.jira,
            )
            .with_account(self.account),
        )
    }

    fn stuck(ctx: &Ctx, state_dir: &StateDir) -> Result<(), Failure> {
        let settings = Settings::of(state_dir);
        keep::Replies::on(ctx.conn).stuck(ctx.reg, ctx.now, &settings)
    }

    fn notes(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        repos: &[prw_types::settings::Repo],
        post: Post,
    ) -> Result<(), Failure> {
        let due = keep::Replies::on(ctx.conn).notes_due()?;
        Self::on_each(ctx, state_dir, repos, due, |ctx, repo, key| {
            PushNote { post }.post_kept(ctx, repo, key);
        });
        Ok(())
    }

    fn replies(
        &self,
        ctx: &mut Ctx,
        state_dir: &StateDir,
        repos: &[prw_types::settings::Repo],
        git: &dyn Git,
        post: Post,
    ) -> Result<(), Failure> {
        let hears = SessionsHear::of(state_dir, self.sessions, self.programs, self.jira, git);
        let settle = SettleWord { hears: &hears };
        let due = keep::Replies::on(ctx.conn).keys_due()?;
        Self::on_each(ctx, state_dir, repos, due, |ctx, repo, key| {
            if post.due(ctx, repo, key) > 0 {
                settle.after_replies(ctx.conn, key);
            }
        });
        Ok(())
    }

    fn on_each(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        repos: &[prw_types::settings::Repo],
        due: Vec<String>,
        send: impl Fn(&mut Ctx, &prw_types::settings::Repo, &str),
    ) {
        let settings = Settings::of(state_dir);
        for key in due {
            if ctx.reg.is_running(&key) {
                continue;
            }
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
                send(ctx, &repo, &key);
            }
        }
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
            if ended && !used && !ctx.reg.is_running(&key) {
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
