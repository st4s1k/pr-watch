use prw_core::config::Settings;
use prw_core::filelock::FileLock;
use prw_store::checkouts::Checkouts;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use std::path::Path;

use prw_core::log;
use prw_pr::engine::Ctx;
use prw_pr::lane::DirectCtx;
use prw_pr::request::PullRequest;
use prw_sessions::record::Record;
use prw_store::check::Round;
use prw_store::keep;
use prw_store::prjob::PrWork;
use prw_types::failure::{usage, Failure};

use crate::note::PushNote;
use crate::parts::PushParts;
use crate::post::Post;
use crate::push::Push;
use crate::reply::ReplyDraft;
use crate::rules::act::{ActRule, WorktreeSnap};
use crate::settleword::SettleWord;

pub struct Act<'a> {
    pub parts: Option<PushParts<'a>>,
}

impl Act<'_> {
    pub fn run(&self, round: &mut Round) {
        let Some(parts) = self.parts else {
            return;
        };
        let push = parts.push();
        let post = parts.post();
        let (state_dir, repos) = (round.state_dir, round.repos);
        let checkouts = parts.checkouts(state_dir);
        let ctx = &mut Ctx::of(round);
        Self::ran("unsent", PullRequest::sweep_unsent(ctx));
        Self::ran("pushes", Self::pushes(ctx, state_dir, &push));
        Self::ran("stuck", Self::stuck(ctx, state_dir));
        Self::ran("held words", Self::held_words(parts, ctx, state_dir));
        Self::ran("notes", Self::notes(ctx, state_dir, repos, post));
        Self::ran("not changed", ReplyDraft::not_changed_due(ctx, state_dir));
        Self::ran("replies", Self::replies(parts, ctx, state_dir, repos, post));
        Self::worktrees(ctx, state_dir, &checkouts);
    }

    fn ran(part: &str, done: Result<(), Failure>) {
        if let Err(why) = done {
            log::action(&format!("push: {part}: {}", why.line));
        }
    }

    fn pushes(ctx: &mut Ctx, state_dir: &StateDir, push: &Push) -> Result<(), Failure> {
        for key in PullRequest::free_keys(ctx)? {
            let done = if ctx.reg.hands_over() {
                Self::hand_over(ctx, state_dir, push, &key)
            } else {
                let Some(_turn) = FileLock::try_take(&state_dir.push_lock())
                    .map_err(|why| usage(format!("push: {why}")))?
                else {
                    continue;
                };
                Self::send(ctx, state_dir, push, &key)
            };
            if let Err(why) = done {
                log::action(&format!("{key}: {}", why.line));
            }
        }
        Ok(())
    }

    fn hand_over(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        push: &Push,
        key: &str,
    ) -> Result<(), Failure> {
        if Self::ready(ctx, state_dir, push, key)?.is_some() {
            PullRequest::handed_over(ctx, key, PrWork::Push);
        }
        Ok(())
    }

    fn held_words(
        parts: PushParts<'_>,
        ctx: &mut Ctx,
        state_dir: &StateDir,
    ) -> Result<(), Failure> {
        let hears = parts.hears(state_dir);
        let settle = SettleWord { hears: &hears };
        for key in PullRequest::free_keys(ctx)? {
            settle.resend_in(&DirectCtx::on(ctx), &key);
        }
        Ok(())
    }

    fn ready(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        push: &Push,
        key: &str,
    ) -> Result<Option<String>, Failure> {
        let Some(pr) =
            PullRequest::read(ctx, key)?.filter(|pr| pr.is_pushing() && !pr.kept().parked)
        else {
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
        if Self::ready(ctx, state_dir, push, key)?.is_none() {
            return Ok(());
        }
        ctx.conn.end_read();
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
        let Some(parts) = self.parts else {
            return Ok(());
        };
        let state_dir = ctx.state_dir;
        let _turn =
            FileLock::wait(&state_dir.push_lock()).map_err(|why| usage(format!("push: {why}")))?;
        Self::send(ctx, state_dir, &parts.push(), key)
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
        parts: PushParts<'_>,
        ctx: &mut Ctx,
        state_dir: &StateDir,
        repos: &[prw_types::settings::Repo],
        post: Post,
    ) -> Result<(), Failure> {
        let hears = parts.hears(state_dir);
        let settle = SettleWord { hears: &hears };
        let due = keep::Replies::on(ctx.conn).keys_due()?;
        Self::on_each(ctx, state_dir, repos, due, |ctx, repo, key| {
            if post.due(ctx, repo, key) > 0 {
                settle.after_replies_in(&DirectCtx::on(ctx), key);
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
            match PullRequest::read(ctx, &key) {
                Err(why) => {
                    log::action(&format!("{key}: a reply or note waits: {}", why.line));
                    continue;
                }
                Ok(Some(pr)) if !pr.is_open() => continue,
                Ok(_) => {}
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
        let live = match Record::live(ctx.conn) {
            Ok(live) => live,
            Err(why) => return log::action(&format!("push: worktrees not swept: {why}")),
        };
        let settings = Settings::of(state_dir);
        for (name, number, folder) in checkouts.all() {
            let pr_key = PrKey::new(name.clone(), number);
            let key = pr_key.to_string();
            let pr_open = PullRequest::read(ctx, &key)
                .ok()
                .flatten()
                .map(|pr| pr.is_open());
            let in_use = live
                .iter()
                .map(|session| &session.folder)
                .any(|at| !at.is_empty() && Path::new(at).starts_with(&folder));
            let Some(repo) = settings.repo(&name) else {
                continue;
            };
            if ActRule::removable_worktree(&WorktreeSnap {
                pr_open,
                in_use,
                running: ctx.reg.is_running(&key),
            }) {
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
