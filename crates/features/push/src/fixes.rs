use prw_core::account::Account;
use prw_core::branches::Branches;
use prw_core::filelock::FileLock;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use std::path::{Path, PathBuf};

use prw_core::git::{said, Git};
use prw_core::programs::Programs;
use prw_core::prreads::PrReads;
use prw_core::prwrites::PrWrites;
use prw_core::sessions::Sessions;
use prw_core::table::Who;
use prw_core::ticketboard::TicketBoard;
use prw_pr::engine::{Answer, Ctx, STAGED_UNREAD};
use prw_pr::item::ItemEvent;
use prw_pr::items::PrItem;
use prw_pr::picture::Picture;
use prw_pr::pr::Pr;
use prw_pr::request::PullRequest;
use prw_sessions::owner::Owner;
use prw_store::keep;
use prw_types::failure::{refused, usage, Failure};

use crate::fixsession::FixSession;
use crate::nopush::NoPush;
use crate::note::PushNote;
use crate::push::{Push, REBASED_FROM};
use crate::rangediff::{Compared, Span};
use crate::reword::Reword;
use crate::treeread::TreeRead;
use prw_pr::items::ItemRow;

const STAGERS: [(&str, &str); 3] = [
    ("fix", "fixes_staged"),
    ("build", "fixes_staged"),
    ("check", "fix_staged"),
];

struct Ends<'a> {
    state_dir: &'a StateDir,
    key: &'a str,
    job: &'a str,
    git: &'a dyn Git,
}

impl Ends<'_> {
    fn word(&self, ctx: &mut Ctx) -> Option<&'static str> {
        let Ends {
            state_dir,
            key,
            job,
            git,
        } = self;
        if let Some((_, word)) = STAGERS
            .iter()
            .find(|(kind, _)| job.starts_with(&format!("{kind}-")))
        {
            return Some(word);
        }
        let picture = ctx.picture(key).ok()?;
        (job.starts_with("conflict-")
            && Owner::of(key, picture.ticket.as_ref(), &picture.branch, Some(*git))
                .held(ctx.conn, state_dir)
                .is_some())
        .then_some("solved")
    }
}

pub struct Staged {
    pub answer: Answer,
    pub outcome: &'static str,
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
}

pub struct Stage<'a> {
    git: &'a dyn Git,
    push: Push<'a>,
}

impl<'a> Stage<'a> {
    pub fn of(
        git: &'a dyn Git,
        writes: &'a dyn PrWrites,
        reads: &'a dyn PrReads,
        branches: &'a dyn Branches,
        sessions: &'a dyn Sessions,
        programs: &'a dyn Programs,
        jira: Option<&'a dyn TicketBoard>,
    ) -> Stage<'a> {
        Stage {
            git,
            push: Push::of(git, writes, reads, branches, sessions, programs, jira),
        }
    }

    #[must_use]
    pub fn with_account(mut self, account: Option<&'a dyn Account>) -> Self {
        self.push = self.push.with_account(account);
        self
    }

    pub fn run(
        &self,
        ctx: &mut Ctx,
        state_dir: &StateDir,
        pr: &PrKey,
        folder: Option<&str>,
        note: Option<&str>,
        review: bool,
    ) -> Result<Staged, Failure> {
        let staged = self.stage(ctx, state_dir, pr, folder, note, review);
        if let Some(why) = staged.as_ref().err().filter(|why| why.code == 1) {
            let key = pr.to_string();
            Push::keep_outcome(ctx, &key, "push_refused", &why.line, String::new());
        }
        staged
    }

    fn stage(
        &self,
        ctx: &mut Ctx,
        state_dir: &StateDir,
        pr: &PrKey,
        folder: Option<&str>,
        note: Option<&str>,
        review: bool,
    ) -> Result<Staged, Failure> {
        let key = pr.to_string();
        FixSession(&key).takes(ctx, &[Pr::WaitsForGitHub])?;
        let kept = PullRequest::load(ctx, &key)?.into_kept();
        let job = kept.job.clone();
        let ends = Ends {
            state_dir,
            key: &key,
            job: &job,
            git: self.git,
        };
        let Some(word) = ends.word(ctx) else {
            let held = ctx.picture(&key).ok().and_then(|picture| {
                Owner::of(
                    &key,
                    picture.ticket.as_ref(),
                    &picture.branch,
                    Some(self.git),
                )
                .nothing_to(ctx.conn, state_dir, "stage")
            });
            return Err(refused(held.unwrap_or_else(|| {
                format!("no fix job runs on {key}: it is {}", ctx.word(&kept.state))
            })));
        };
        let folder: PathBuf = folder.map_or_else(|| state_dir.pr_worktree(pr), PathBuf::from);
        Self::in_worktree(&folder)?;
        let local = self.git.head(&folder).map_err(|why| usage(said(why)))?;
        let staged = self.git.staged(&folder) || Reword(&key).kept(ctx)?.is_some();
        let origin = ctx.picture(&key)?;
        let moved = origin.head.as_ref().is_some_and(|head| *head != local);
        let rebased = moved
            && Branch {
                git: self.git,
                folder: &folder,
                picture: &origin,
                local: local.as_str(),
            }
            .rebased(ctx);
        if !staged && !rebased {
            let no_push = NoPush {
                git: self.git,
                post: self.push.post,
            };
            return no_push.run(ctx, state_dir, &key, &job, &folder);
        }
        if moved && !rebased {
            return Err(refused(format!(
                "your branch and origin have diverged: rebase onto origin/{} and stage again",
                origin.branch
            )));
        }
        let read = if moved {
            origin.head.clone()
        } else {
            Some(local.clone())
        };
        let staged = keep::Staged {
            folder: folder.to_string_lossy().into_owned(),
            head: Some(local.clone()),
            read,
        };
        keep::Keep::on(ctx.conn).put_staged(&key, &staged, ctx.now)?;
        TreeRead::forget(ctx, &key)?;
        if let Some(text) = note {
            PushNote::keep_for(ctx, &key, text)?;
        }
        Self::stage_items(ctx, &key, &job)?;
        Self::wait_for_review(ctx, &key, review)?;
        let _turn = FileLock::wait(&state_dir.push_lock()).map_err(|why| usage(why.to_string()))?;
        let answer = PullRequest::done(ctx, &key, word, &job)?;
        let Some(start) = answer.start.clone().filter(|start| start.kind == "push") else {
            return Ok(Staged::new(answer, "staged"));
        };
        if let Some(why) = self.push.held(ctx, state_dir, &key)? {
            return Ok(Staged {
                held: Some(why),
                ..Staged::new(answer, "held")
            });
        }
        let (outcome, answer) = self.push.run(ctx, state_dir, &key, &start.job)?;
        Ok(Staged::new(answer, outcome.word()))
    }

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

struct Branch<'a> {
    git: &'a dyn Git,
    folder: &'a Path,
    picture: &'a Picture,
    local: &'a str,
}

impl Branch<'_> {
    fn rebased(&self, ctx: &Ctx) -> bool {
        let Branch {
            git,
            folder,
            picture,
            local,
        } = self;
        let (base, origin) = (&picture.base, picture.head_str());
        let fetched = git.fetch(folder, &[base.clone(), picture.branch.clone()]);
        let ahead = format!("refs/remotes/origin/{base}");
        let merge_base = |one: &str, two: &str| git.merge_base(folder, one, two).ok();
        let (Ok(()), Some(new_base)) = (fetched, merge_base(local, &ahead)) else {
            return false;
        };
        let below = (picture.base_pr.get() > 0)
            .then(|| {
                let under = format!("{}#{}", PrKey::repo_of(&picture.key)?, picture.base_pr);
                keep::Keep::on(ctx.conn)
                    .note_get(REBASED_FROM, &under)
                    .ok()?
            })
            .flatten()
            .filter(|sha| git.is_ancestor(folder, sha, origin));
        let Some(old_base) =
            below.or_else(|| merge_base(origin, new_base.as_str()).map(|sha| sha.to_string()))
        else {
            return false;
        };
        let compared = Compared::compare(
            *git,
            folder,
            Span {
                base: old_base.as_str(),
                head: origin,
            },
            Span {
                base: new_base.as_str(),
                head: local,
            },
        );
        compared.paired == Some(true)
            && self
                .identities(old_base.as_str(), origin)
                .is_some_and(|old| {
                    !old.is_empty() && Some(old) == self.identities(new_base.as_str(), local)
                })
    }

    fn identities(&self, base: &str, head: &str) -> Option<Vec<String>> {
        self.git.commit_lines(self.folder, base, head).ok()
    }
}

#[cfg(test)]
#[path = "tests/fixes.rs"]
mod tests;
