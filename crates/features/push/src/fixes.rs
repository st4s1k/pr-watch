use prw_core::filelock::FileLock;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use std::path::{Path, PathBuf};

use prw_core::git::{said, Git};
use prw_core::state::State;
use prw_pr::engine::{Answer, Ctx};
use prw_pr::items::ItemRow;
use prw_pr::picture::Picture;
use prw_pr::pr::Pr;
use prw_pr::rangediff::{Compared, Span};
use prw_pr::readat::ReadAt;
use prw_pr::request::PullRequest;
use prw_sessions::owner::Owner;
use prw_store::door;
use prw_store::keep::Say;
use prw_store::shell::{Shell, ShellError};
use prw_types::failure::{refused, usage, Failure};

use crate::fixsession::FixSession;
use crate::nopush::NoPush;
use crate::parts::PushParts;
use crate::push::Push;
use crate::rebasedfrom::RebasedFrom;
use crate::reword::Reword;
use crate::rules::fixes::{
    FixesRule, LocalItemSnap, OriginRelation, StageAction, StageSnap, WorkFlags,
};

struct Ends<'a> {
    state_dir: &'a StateDir,
    key: &'a str,
    job: &'a str,
    git: &'a dyn Git,
}

impl Ends<'_> {
    fn word(&self, ctx: &Ctx) -> Result<Option<&'static str>, Failure> {
        if let Some(word) = FixesRule::ends_word(self.job, false) {
            return Ok(Some(word));
        }
        let held = self.owned(ctx, |owner| owner.held(ctx.conn, self.state_dir))?;
        Ok(FixesRule::ends_word(self.job, held.is_some()))
    }

    fn holder(&self, ctx: &Ctx) -> Result<Option<String>, Failure> {
        self.owned(ctx, |owner| {
            owner.nothing_to(ctx.conn, self.state_dir, "stage")
        })
    }

    fn owned(
        &self,
        ctx: &Ctx,
        ask: impl FnOnce(&Owner) -> Result<Option<String>, Failure>,
    ) -> Result<Option<String>, Failure> {
        let Ok(picture) = ctx.picture(self.key) else {
            return Ok(None);
        };
        ask(&Owner::of(
            self.key,
            picture.ticket.as_ref(),
            &picture.branch,
            Some(self.git),
        ))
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
    pub(crate) parts: PushParts<'a>,
}

impl Stage<'_> {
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
        FixSession(&key).takes(
            ctx,
            &[Pr::ChecksRunning, Pr::WaitsForApproval, Pr::ReadyToMerge],
        )?;
        let kept = PullRequest::load(ctx, &key)?.into_kept();
        let job = kept.job.clone();
        let git = self.parts.git;
        let ends = Ends {
            state_dir,
            key: &key,
            job: &job,
            git,
        };
        let no_job = |held| FixSession(&key).no_job(held, &ctx.word(&kept.state));
        let word = match ends.word(ctx) {
            Ok(Some(word)) => word,
            Ok(None) => return Err(no_job(ends.holder(ctx))),
            Err(why) => return Err(no_job(Err(why))),
        };
        let folder: PathBuf = folder.map_or_else(|| state_dir.pr_worktree(pr), PathBuf::from);
        Self::in_worktree(&folder)?;
        let snap = self.stage_snap(ctx, &key, &job, &folder, review, note)?;
        let decision = FixesRule::decide_stage(&snap, word)?;
        if decision.actions.contains(&StageAction::RunNoPush) {
            let no_push = NoPush {
                git,
                post: self.parts.post(),
            };
            return no_push.run(ctx, state_dir, &key, &job, &folder);
        }
        self.apply_stage(ctx, state_dir, &key, &job, word, &decision)
    }

    fn stage_snap(
        &self,
        ctx: &Ctx,
        key: &str,
        job: &str,
        folder: &Path,
        review_requested: bool,
        note: Option<&str>,
    ) -> Result<ReadAt<StageSnap>, Failure> {
        let git = self.parts.git;
        let local = git.head(folder).map_err(|why| usage(said(why)))?;
        let flags = WorkFlags {
            git_staged: git.staged(folder).map_err(|why| refused(said(why)))?,
            reword_kept: Reword(key).kept(ctx)?.is_some(),
        };
        let origin = ctx.fresh_picture(key)?;
        let moved = origin.head.as_ref().is_some_and(|head| *head != local);
        let relation = if !moved {
            OriginRelation::SameHead
        } else if (Branch {
            git,
            folder,
            picture: &origin,
            local: local.as_str(),
        })
        .rebased(ctx)?
        {
            OriginRelation::Rebased
        } else {
            OriginRelation::Diverged
        };
        let rows = ItemRow::list(ctx, key)?;
        let has_staged_finding = rows
            .iter()
            .any(|row| row.kind == "finding" && row.state == "staged");
        let local_items = rows
            .iter()
            .filter(|row| row.state == "fixed_locally")
            .map(|row| LocalItemSnap {
                id: row.item.clone(),
                version: row.version,
                is_finding: row.kind == "finding",
            })
            .collect();
        let kept_say = door::Kept::read(ctx.conn, Say::TABLE, &Say::note_key(key))?;
        let note_say_version = kept_say.as_ref().map_or(0, |k| k.version);
        let note_say_needs_write = kept_say
            .as_ref()
            .is_none_or(|k| matches!(Say::parse(&k.state), Some(Say::Posted | Say::Dropped)));
        let version = PullRequest::load(ctx, key)?.version();
        let read_head = if moved {
            origin.head.clone()
        } else {
            Some(local.clone())
        };
        ReadAt::of(
            read_head,
            version,
            StageSnap {
                key: key.to_string(),
                job: job.to_string(),
                folder: folder.to_string_lossy().into_owned(),
                note: note.map(String::from),
                note_say_version,
                note_say_needs_write,
                local_head: local,
                origin_branch: origin.branch.clone(),
                relation,
                flags,
                review_requested,
                has_staged_finding,
                local_items,
            },
        )
        .ok_or_else(|| refused(format!("{key} has no head commit")))
    }

    fn apply_stage(
        &self,
        ctx: &mut Ctx,
        state_dir: &StateDir,
        key: &str,
        job: &str,
        word: &str,
        decision: &prw_store::decision::Decision<StageAction>,
    ) -> Result<Staged, Failure> {
        Shell {
            reg: ctx.reg,
            now: ctx.now,
        }
        .apply_changes(ctx.conn, &decision.changes)
        .map_err(ShellError::into_failure)?;
        let _turn = FileLock::wait(&state_dir.push_lock()).map_err(|why| usage(why.to_string()))?;
        let answer = PullRequest::done(ctx, key, word, job)?;
        let Some(start) = answer.start.clone().filter(|start| start.kind == "push") else {
            return Ok(Staged::new(answer, "staged"));
        };
        let push = self.parts.push();
        if let Some(why) = push.held(ctx, state_dir, key)? {
            return Ok(Staged {
                held: Some(why),
                ..Staged::new(answer, "held")
            });
        }
        let (outcome, answer) = push.run(ctx, state_dir, key, &start.job)?;
        Ok(Staged::new(answer, outcome.word()))
    }

    fn in_worktree(folder: &Path) -> Result<(), Failure> {
        if folder.join(".git").exists() {
            return Ok(());
        }
        Err(refused(format!(
            "{} is no worktree: `ticket-workflow checkout` makes the PR's",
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
    fn rebased(&self, ctx: &Ctx) -> Result<bool, Failure> {
        let Branch {
            git,
            folder,
            picture,
            local,
        } = self;
        let (base, origin) = (&picture.base, picture.head_str());
        let qualify = |name: &str| {
            if name.starts_with("refs/") {
                name.to_string()
            } else {
                format!("refs/heads/{name}")
            }
        };
        let fetched = git.fetch(folder, &[qualify(base), qualify(&picture.branch)]);
        let ahead = format!("refs/remotes/origin/{base}");
        let merge_base = |one: &str, two: &str| git.merge_base(folder, one, two).ok();
        let (Ok(()), Some(new_base)) = (fetched, merge_base(local, &ahead)) else {
            return Ok(false);
        };
        let old_heads = match PrKey::repo_of(&picture.key).filter(|_| picture.base_pr.get() > 0) {
            Some(repo) => RebasedFrom::heads(ctx.conn, &format!("{repo}#{}", picture.base_pr))?,
            None => Vec::new(),
        };
        let below = RebasedFrom::stood_on(&old_heads, |sha| git.is_ancestor(folder, sha, origin))
            .map(String::from);
        let Some(old_base) =
            below.or_else(|| merge_base(origin, new_base.as_str()).map(|sha| sha.to_string()))
        else {
            return Ok(false);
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
        Ok(compared.paired == Some(true)
            && self
                .identities(old_base.as_str(), origin)
                .is_some_and(|old| {
                    !old.is_empty() && Some(old) == self.identities(new_base.as_str(), local)
                }))
    }

    fn identities(&self, base: &str, head: &str) -> Option<Vec<String>> {
        self.git.commit_lines(self.folder, base, head).ok()
    }
}

#[cfg(test)]
#[path = "tests/fixes.rs"]
mod tests;
