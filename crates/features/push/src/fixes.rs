//! `prw fixes-staged <repo> <pr> [--note <file>] [--folder <path>]`: a session ends its job with "fixes staged". The
//! fixes stay where they are staged, and its note with them (note.rs). When Private review is on and a finding of the
//! review is among them, the review reads them first; then with Auto-push on the app pushes them, with it off they
//! wait for you. A branch the session rebased onto the PR's base is taken too, when its patches are origin's, one for one
//! (`rebase_of`): the lease is on the head the app read, never a plain force.
use prw_core::checkouts::Checkouts;
use prw_core::prkey::PrKey;
use prw_core::statedir::StateDir;
use std::path::{Path, PathBuf};

use prw_core::git::{said, Git};
use prw_core::keep;
use prw_core::table::Who;
use prw_core::wire::{refused, usage, Failure};
use prw_pr::engine::{Answer, Ctx, STAGED_UNREAD};
use prw_pr::item::ItemEvent;
use prw_pr::items::PrItem;
use prw_pr::picture::Picture;
use prw_pr::request::PullRequest;
use prw_sessions::owner::Owner;

use crate::nopush::NoPush;
use crate::note::PushNote;
use crate::push::{Push, REBASED_FROM};
use crate::rangediff::{Compared, Span};
use crate::treeread::TreeRead;
use prw_pr::items::ItemRow;

/// The jobs whose done is "fixes staged", and the word each one ends with.
const STAGERS: [(&str, &str); 3] = [
    ("fix", "fixes_staged"),
    ("build", "fixes_staged"),
    ("check", "fix_staged"),
];

/// A job of `key` that may end with "fixes staged".
struct Ends<'a> {
    state_dir: &'a StateDir,
    key: &'a str,
    job: &'a str,
}

impl Ends<'_> {
    /// The word the job ends with, none when it is no job of a session that stages. A conflict job stages only when a
    /// session or a claim of yours holds the PR: that session solved the conflict by rebasing it.
    fn word(&self, ctx: &mut Ctx) -> Option<&'static str> {
        let Ends {
            state_dir,
            key,
            job,
        } = self;
        if let Some((_, word)) = STAGERS
            .iter()
            .find(|(kind, _)| job.starts_with(&format!("{kind}-")))
        {
            return Some(word);
        }
        let picture = ctx.picture(key).ok()?;
        (job.starts_with("conflict-")
            && Owner::of(key, &picture.ticket, &picture.branch)
                .held(ctx.conn, state_dir)
                .is_some())
        .then_some("solved")
    }
}

pub struct Staged {
    pub answer: Answer,
    /// `pushed`, `lease_lost`, `staged` (the review reads them first, or Auto-push is off) or `held` (your own
    /// checkout forbids it): the last three pushed nothing.
    pub outcome: &'static str,
    /// Why the push is held, when it is (local.rs).
    pub held: Option<String>,
}

impl Staged {
    pub(crate) fn new(answer: Answer, outcome: &'static str) -> Staged {
        Staged {
            answer,
            outcome,
            held: None,
        }
    }

    /// The session's word that it staged its fixes in `folder` (the PR's worktree when none is said), with the text of its
    /// push `note` if it wrote one. `review`: Private review reads the PR's staged findings before the push.
    pub fn run(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        pr: &PrKey,
        folder: Option<&str>,
        note: Option<&str>,
        review: bool,
    ) -> Result<Staged, Failure> {
        let key = pr.to_string();
        let kept = PullRequest::load(ctx, &key)?.into_kept();
        let job = kept.job.clone();
        let ends = Ends {
            state_dir,
            key: &key,
            job: &job,
        };
        let Some(word) = ends.word(ctx) else {
            let held = ctx.picture(&key).ok().and_then(|picture| {
                Owner::of(&key, &picture.ticket, &picture.branch)
                    .nothing_to(ctx.conn, state_dir, "stage")
            });
            return Err(refused(held.unwrap_or_else(|| {
                format!("no fix job runs on {key}: it is {}", ctx.word(&kept.state))
            })));
        };
        let folder: PathBuf =
            folder.map_or_else(|| Checkouts::new(state_dir).pr_worktree(pr), PathBuf::from);
        let git = Git::find().map_err(usage)?;
        Self::in_worktree(&folder)?;
        let local = git
            .run(&folder, &["rev-parse", "HEAD"])
            .map_err(|why| usage(said(why)))?;
        let staged = git.run(&folder, &["diff", "--cached", "--quiet"]).is_err();
        let origin = ctx.picture(&key)?;
        let moved = !origin.head.is_empty() && origin.head != local;
        let rebased = moved
            && Branch {
                git: &git,
                folder: &folder,
                picture: &origin,
                local: &local,
            }
            .rebased(ctx);
        if !staged && !rebased {
            return NoPush::run(ctx, state_dir, &key, &job, &folder);
        }
        if moved && !rebased {
            return Err(refused(format!(
                "your branch and origin have diverged: rebase onto origin/{} and stage again",
                origin.branch
            )));
        }
        let read = if moved { &origin.head } else { &local };
        let staged = keep::Staged {
            folder: folder.to_string_lossy().into_owned(),
            head: local.clone(),
            read: read.clone(),
        };
        keep::Keep::on(ctx.conn).put_staged(&key, &staged, ctx.now)?;
        TreeRead::forget(ctx, &key)?;
        if let Some(text) = note {
            PushNote::keep_for(ctx, &key, text)?;
        }
        Self::stage_items(ctx, &key, &job)?;
        Self::wait_for_review(ctx, &key, review)?;
        let answer = PullRequest::done(ctx, &key, word, &job)?;
        let Some(start) = answer.start.clone().filter(|start| start.kind == "push") else {
            return Ok(Staged::new(answer, "staged"));
        };
        if let Some(why) = Push::held(ctx, state_dir, &key)? {
            return Ok(Staged {
                held: Some(why),
                ..Staged::new(answer, "held")
            });
        }
        let (outcome, answer) = Push::run(ctx, state_dir, &key, &start.job)?;
        Ok(Staged::new(answer, outcome.word()))
    }

    /// The review's own findings among the staged fixes wait for the review to read them; the end of a pass takes the wait
    /// away (reviews' `ReviewPass::ended_on`).
    fn wait_for_review(ctx: &mut Ctx, key: &str, review: bool) -> Result<(), Failure> {
        let finding_staged = ItemRow::list(ctx, key)?
            .iter()
            .any(|row| row.kind == "finding" && row.state == "staged");
        if review && finding_staged {
            keep::Keep::on(ctx.conn).note_put(STAGED_UNREAD, key, "1")
        } else {
            keep::Keep::on(ctx.conn).note_del(STAGED_UNREAD, key)
        }
    }

    /// Each item the session fixed is staged with them.
    fn stage_items(ctx: &mut Ctx, key: &str, job: &str) -> Result<(), Failure> {
        for row in ItemRow::list(ctx, key)?
            .iter()
            .filter(|row| row.state == "fixed_locally")
        {
            PrItem::of(key, &row.item).advance(ctx, ItemEvent::Stage, Who::Session(job), job)?;
        }
        Ok(())
    }

    fn in_worktree(folder: &Path) -> Result<(), Failure> {
        if folder.join(".git").exists() {
            return Ok(());
        }
        Err(refused(format!(
            "{} is no worktree: `prw checkout` makes the PR's",
            folder.display()
        )))
    }
}

/// The branch at `local` in `folder`, against origin's (`picture.head`).
struct Branch<'a> {
    git: &'a Git,
    folder: &'a Path,
    picture: &'a Picture,
    local: &'a str,
}

impl Branch<'_> {
    /// True when the branch is origin's rebased onto a new base: each patch of origin's branch has its match in the
    /// local one, and none is added or lost. The old base is the head a PR below it had before its own push (kept at
    /// that push) or where origin's branch left its base; the new base is where the local branch leaves it.
    fn rebased(&self, ctx: &Ctx) -> bool {
        let Branch {
            git,
            folder,
            picture,
            local,
        } = self;
        let (base, origin) = (&picture.base, &picture.head);
        let fetched = git.run(folder, &["fetch", "-q", "origin", base, &picture.branch]);
        let ahead = format!("refs/remotes/origin/{base}");
        let merge_base = |one: &str, two: &str| git.run(folder, &["merge-base", one, two]).ok();
        let (Ok(_), Some(new_base)) = (fetched, merge_base(local, &ahead)) else {
            return false;
        };
        let below = (picture.base_pr > 0)
            .then(|| {
                let under = format!("{}#{}", PrKey::repo_of(&picture.key)?, picture.base_pr);
                keep::Keep::on(ctx.conn)
                    .note_get(REBASED_FROM, &under)
                    .ok()?
            })
            .flatten()
            .filter(|sha| {
                git.run(folder, &["merge-base", "--is-ancestor", sha, origin])
                    .is_ok()
            });
        let Some(old_base) = below.or_else(|| merge_base(origin, &new_base)) else {
            return false;
        };
        let compared = Compared::compare(
            git,
            folder,
            Span {
                base: &old_base,
                head: origin,
            },
            Span {
                base: &new_base,
                head: local,
            },
        );
        // range-diff pairs any commit with any other: only a patch kept as it was (same author, date and subject) is a rebase
        compared.paired == Some(true)
            && self.identities(&old_base, origin).is_some_and(|old| {
                !old.is_empty() && Some(old) == self.identities(&new_base, local)
            })
    }

    /// Who wrote each patch of `base..head`, when and under which subject, oldest first: a rebase keeps all three.
    fn identities(&self, base: &str, head: &str) -> Option<Vec<String>> {
        let range = format!("{base}..{head}");
        let log = self
            .git
            .run(
                self.folder,
                &["log", "--reverse", "--format=%ae%x09%at%x09%s", &range],
            )
            .ok()?;
        Some(log.lines().map(String::from).collect())
    }
}
