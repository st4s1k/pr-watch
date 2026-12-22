use prw_core::config::Settings;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use std::path::Path;

use crate::carry::Carry;
use crate::lease::Sent;
use crate::local::Local;
use crate::note::PushNote;
use crate::parts::PushParts;
use crate::rebasedfrom::RebasedFrom;
use crate::reword::Reword;
use crate::rules::push::{PushAction, PushReplySnap, PushRule, PushSnap, StagedItemSnap};
use crate::settleword::SettleWord;
use crate::target::Target;
use crate::yourcall::YourCall;
use crate::Error;
use prw_core::git::said;
use prw_core::log;
use prw_core::state::State;
use prw_pr::engine::{Answer, Ctx};
use prw_pr::items::ItemRow;
use prw_pr::lane::{CtxLane, DirectCtx};
use prw_pr::picture::{Picture, Thread};
use prw_pr::pr::Pr;
use prw_pr::readat::ReadAt;
use prw_pr::request::PullRequest;
use prw_pr::treeread::TreeRead;
use prw_sessions::owner::Owner;
use prw_sessions::tell::Tell;
use prw_store::decision::Decision;
use prw_store::door;
use prw_store::keep::{self, Say};
use prw_store::pushoutcome::PushOutcome;
use prw_store::shell::{Shell, ShellError};
use prw_types::failure::{refused, usage, Failure};
use prw_types::settings::Repo;

pub struct Push<'a> {
    pub(crate) parts: PushParts<'a>,
}

struct OutcomeWrite<'a> {
    key: &'a str,
    job: &'a str,
    outcome: &'a Outcome,
    staged: &'a keep::Staged,
    pushed: Option<&'a prw_types::CommitSha>,
    version: Option<i64>,
}

struct PushedFollowUp<'a> {
    state_dir: &'a StateDir,
    repo: &'a Repo,
    key: &'a str,
    job: &'a str,
    outcome: &'a Outcome,
    staged: &'a keep::Staged,
    base: &'a str,
    branch: &'a str,
    ids: &'a [String],
    pushed: Option<&'a prw_types::CommitSha>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Pushed,
    LeaseLost,
    Refused(String),
}

impl Outcome {
    pub fn word(&self) -> &'static str {
        match self {
            Outcome::Pushed => "pushed",
            Outcome::LeaseLost => "lease_lost",
            Outcome::Refused(_) => "push_refused",
        }
    }

    fn reason(&self) -> Option<&str> {
        match self {
            Outcome::Refused(words) => Some(words),
            Outcome::Pushed | Outcome::LeaseLost => None,
        }
    }
}

pub const HOLD: &str = "pushhold";

pub const LOST: &str = "pushlost";

impl Push<'_> {
    pub fn held(
        &self,
        ctx: &mut Ctx,
        state_dir: &StateDir,
        key: &str,
    ) -> Result<Option<String>, Failure> {
        self.held_in(&DirectCtx::on(ctx), state_dir, key)
    }

    pub fn held_in(
        &self,
        lane: &impl CtxLane,
        state_dir: &StateDir,
        key: &str,
    ) -> Result<Option<String>, Failure> {
        let pr_key: PrKey = key.parse()?;
        let name = pr_key.repo();
        let found = lane.read(|ctx| {
            let Some(staged) = keep::Keep::on(ctx.conn).staged(key)? else {
                return Ok::<_, Failure>(None);
            };
            Ok(Some((staged, ctx.picture(key)?.branch)))
        })??;
        let Some((staged, branch)) = found else {
            return Ok(None);
        };
        let repo = pr_key
            .repo_name()
            .and_then(|repo| Settings::of(state_dir).repo_with_login(&repo, self.parts.account()))
            .ok_or_else(|| refused(format!("{name} is not a watched repo")))?;
        let staged_head = staged
            .head
            .as_ref()
            .map_or("", prw_types::CommitSha::as_str);
        let staged_read = staged
            .read
            .as_ref()
            .map_or("", prw_types::CommitSha::as_str);
        let why = Local::problem(
            self.parts.git,
            &repo,
            Path::new(&staged.folder),
            &branch,
            [staged_head, staged_read],
        );
        let (key_s, why_s) = (key.to_string(), why.clone());
        lane.write(move |ctx| {
            let decision = PushRule::held_decision(&key_s, why_s.as_deref());
            Shell {
                reg: ctx.reg,
                now: ctx.now,
            }
            .apply_changes(ctx.conn, &decision.changes)
            .map_err(ShellError::into_failure)
        })??;
        Ok(why)
    }

    pub fn run(
        &self,
        ctx: &mut Ctx,
        state_dir: &StateDir,
        key: &str,
        job: &str,
    ) -> Result<(Outcome, Answer), Failure> {
        self.run_in(&DirectCtx::on(ctx), state_dir, key, job, None)
    }

    pub fn run_in(
        &self,
        lane: &impl CtxLane,
        state_dir: &StateDir,
        key: &str,
        job: &str,
        version: Option<i64>,
    ) -> Result<(Outcome, Answer), Failure> {
        let pr_key: PrKey = key.parse()?;
        let name = pr_key.repo();
        let repo = pr_key
            .repo_name()
            .and_then(|repo| Settings::of(state_dir).repo_with_login(&repo, self.parts.account()))
            .ok_or_else(|| refused(format!("{name} is not a watched repo")))?;
        let read = lane.read(|ctx| {
            let Some(staged) = keep::Keep::on(ctx.conn).staged(key)? else {
                return Ok::<_, Failure>(None);
            };
            let pr_state = PullRequest::read(ctx, key)?.map(|pr| pr.state());
            let picture = ctx.fresh_picture(key)?;
            let ids = Self::staged_ids(ctx, key)?;
            let message = Reword(key).kept(ctx)?;
            Ok(Some((staged, picture, ids, message, pr_state)))
        })??;
        let outcome = match read {
            Some((staged, picture, ids, message, pr_state)) => {
                self.check_ready_to_push(lane, &repo, &pr_key, &picture.branch, pr_state, version)?;
                let outcome = self
                    .fold_and_push(&staged, &picture.branch, message)
                    .map_err(|why| {
                        log::action(&format!("{key}: push failed: {why}"));
                        usage(format!(
                            "{key}: the push failed, the next check tries again: {why}"
                        ))
                    })?;
                let pushed = (outcome == Outcome::Pushed)
                    .then(|| self.parts.git.head(Path::new(&staged.folder)))
                    .and_then(Result::ok);
                Self::write_push_outcome_in(
                    lane,
                    &OutcomeWrite {
                        key,
                        job,
                        outcome: &outcome,
                        staged: &staged,
                        pushed: pushed.as_ref(),
                        version,
                    },
                )?;
                self.after_pushed_in(
                    lane,
                    &PushedFollowUp {
                        state_dir,
                        repo: &repo,
                        key,
                        job,
                        outcome: &outcome,
                        staged: &staged,
                        base: &picture.base,
                        branch: &picture.branch,
                        ids: &ids,
                        pushed: pushed.as_ref(),
                    },
                );
                outcome
            }
            None => Outcome::Pushed,
        };
        let answer = match &outcome {
            Outcome::Refused(words) => {
                log::action(&format!("{key}: the push is refused: {words}"));
                YourCall {
                    key,
                    job,
                    word: outcome.word(),
                    because: words,
                    moves: false,
                }
                .send_in(lane, self.parts.git, self.parts.host)?
            }
            Outcome::Pushed | Outcome::LeaseLost => {
                let (key_s, word_s, job_s, reason_s) = (
                    key.to_string(),
                    outcome.word().to_string(),
                    job.to_string(),
                    outcome.reason().map(String::from),
                );
                lane.write(move |ctx| {
                    if let Some(expected) = version {
                        PullRequest::assert_version(ctx, &key_s, expected)?;
                    }
                    PullRequest::done_because(ctx, &key_s, &word_s, &job_s, reason_s.as_deref())
                })??
            }
        };
        Ok((outcome, answer))
    }

    fn check_ready_to_push(
        &self,
        lane: &impl CtxLane,
        repo: &Repo,
        pr: &PrKey,
        branch: &str,
        pr_state: Option<Pr>,
        version: Option<i64>,
    ) -> Result<(), Failure> {
        let key = pr.to_string();
        PushRule::check_pushing(&key, pr_state)?;
        PushRule::check_branch(&key, branch)?;
        Target::still_open(self.parts.host, repo, pr)?;
        lane.read(|ctx| {
            if let Some(expected) = version {
                PullRequest::assert_version(ctx, &key, expected)?;
            }
            let current = PullRequest::read(ctx, &key)?.map(|pr| pr.state());
            PushRule::check_pushing(&key, current)
        })??;
        Ok(())
    }

    fn write_push_outcome_in(lane: &impl CtxLane, info: &OutcomeWrite<'_>) -> Result<(), Failure> {
        let OutcomeWrite {
            key,
            job,
            outcome,
            staged,
            pushed,
            version,
        } = *info;
        let outcome_c = match outcome {
            Outcome::Pushed => Outcome::Pushed,
            Outcome::LeaseLost => Outcome::LeaseLost,
            Outcome::Refused(words) => Outcome::Refused(words.clone()),
        };
        let (key_s, job_s, staged_head, staged_read, pushed_c) = (
            key.to_string(),
            job.to_string(),
            staged.head.clone(),
            staged.read.clone(),
            pushed.cloned(),
        );
        lane.write(move |ctx| {
            if let Some(expected) = version {
                PullRequest::assert_version(ctx, &key_s, expected)?;
            }
            let snap = Self::outcome_snap(ctx, &key_s, &job_s, staged_head, pushed_c)?;
            let read = ReadAt::of(staged_read, version.unwrap_or(0), snap)
                .ok_or_else(|| refused(format!("{key_s}: staged read head is missing")))?;
            let decision = PushRule::decide_outcome(&read, &outcome_c, &key_s, ctx.now);
            Self::apply_outcome_decision(ctx, &key_s, decision)
        })?
    }

    pub(crate) fn apply_outcome_decision(
        ctx: &mut Ctx,
        key: &str,
        decision: Decision<PushAction>,
    ) -> Result<(), Failure> {
        Shell {
            reg: ctx.reg,
            now: ctx.now,
        }
        .apply_changes(ctx.conn, &decision.changes)
        .map_err(ShellError::into_failure)?;
        let (reg, now) = (ctx.reg, ctx.now);
        let move_one = |conn: &mut prw_store::store::Db, what: &str, who: &str, change| {
            let moved = Shell { reg, now }.apply_changes(conn, &[change]);
            if let Err(why) = moved {
                log::action(&format!(
                    "{key}: {what} {who} stays: {}",
                    ShellError::into_failure(why).line
                ));
            }
        };
        for action in decision.actions {
            match action {
                PushAction::MoveItem { id, change } => move_one(ctx.conn, "item", &id, change),
                PushAction::MoveReply { id, change } => {
                    move_one(ctx.conn, "reply", &id.to_string(), change);
                }
                PushAction::MovePicture { head, level } => {
                    Picture::moved(ctx, key, &head, level)?;
                }
                PushAction::RecordPushed { head, ids } => {
                    Self::record(ctx, key, head.as_str(), &ids)?;
                }
                PushAction::ClearStaged => {
                    keep::Keep::on(ctx.conn).clear_staged(key)?;
                }
                PushAction::ForgetReadTree => TreeRead::forget(ctx, key)?,
                PushAction::ForgetTold { session_id } => {
                    Tell::of(&session_id, key).forget_told(ctx.conn)?;
                }
                PushAction::MovePrYourCall { .. } | PushAction::DonePr { .. } => {}
            }
        }
        Ok(())
    }

    pub(crate) fn outcome_snap(
        ctx: &Ctx,
        key: &str,
        job: &str,
        staged_head: Option<prw_types::CommitSha>,
        pushed_head: Option<prw_types::CommitSha>,
    ) -> Result<PushSnap, Failure> {
        let staged_items = ItemRow::list(ctx, key)?
            .into_iter()
            .filter(|row| row.state == "staged")
            .map(|row| StagedItemSnap {
                id: row.item,
                version: row.version,
            })
            .collect();
        let mut written_replies = Vec::new();
        for reply in keep::Replies::on(ctx.conn).written(key)? {
            let note = format!("{key}/{}", reply.thread);
            let mark = keep::Keep::on(ctx.conn)
                .note_get(Thread::SAID_FOR, &note)?
                .unwrap_or_else(|| reply.thread.clone());
            let version = door::Kept::read(ctx.conn, Say::TABLE, &Say::reply_key(key, reply.id))?
                .map_or(0, |kept| kept.version);
            written_replies.push(PushReplySnap {
                id: reply.id,
                thread: reply.thread,
                version,
                mark,
            });
        }
        let holder_id = Tell::holder(ctx.conn, key)
            .map_err(Owner::unread)?
            .map(|one| one.id.to_string());
        let has_read_tree = keep::Keep::on(ctx.conn)
            .note_get("read-tree", key)?
            .is_some();
        Ok(PushSnap {
            job: job.to_string(),
            staged_head,
            pushed_head,
            holder_id,
            staged_items,
            written_replies,
            has_read_tree,
            rebased_from: RebasedFrom::heads(ctx.conn, key)?,
        })
    }

    fn after_pushed_in(&self, lane: &impl CtxLane, info: &PushedFollowUp<'_>) {
        let PushedFollowUp {
            state_dir,
            repo,
            key,
            job,
            outcome,
            staged,
            base,
            branch,
            ids,
            pushed,
        } = *info;
        if *outcome == Outcome::Pushed {
            self.parts.checkouts(state_dir).pushed(repo);
        }
        if let Some(head) = pushed {
            let staged_head = staged
                .head
                .as_ref()
                .map_or("", prw_types::CommitSha::as_str);
            if Local::follow(self.parts.git, repo, branch, staged_head, head) {
                log::action(&format!(
                    "{key}: your local branch {branch} moved to the pushed head"
                ));
            }
            if staged.read != staged.head {
                Carry::after_push_in(
                    lane,
                    self.parts.git,
                    Path::new(&staged.folder),
                    key,
                    base,
                    head.as_str(),
                );
            }
        }
        if *outcome == Outcome::Pushed {
            let post = self.parts.post();
            PushNote { post }.post_kept_in(lane, repo, key);
            post.due_in(lane, repo, key);
        }
        if let Some(head) = pushed {
            let staged_read = staged
                .read
                .as_ref()
                .map_or("", prw_types::CommitSha::as_str);
            TreeRead::after_push_in(
                lane,
                self.parts.git,
                Path::new(&staged.folder),
                key,
                staged_read,
                head.as_str(),
                job,
            );
            SettleWord {
                hears: &self.parts.hears(state_dir),
            }
            .after_push_in(lane, key, head.as_str(), ids);
        }
    }

    pub(crate) fn keep_outcome(ctx: &Ctx, key: &str, word: &str, why: &str, head: String) {
        let outcome = PushOutcome {
            at: ctx.now,
            word: word.into(),
            why: why.into(),
            head,
        };
        if let Err(failed) = outcome.put(ctx.conn, key) {
            log::action(&format!(
                "{key}: the push outcome is not kept: {}",
                failed.line
            ));
        }
    }

    fn staged_ids(ctx: &Ctx, key: &str) -> Result<Vec<String>, Failure> {
        Ok(ItemRow::list(ctx, key)?
            .into_iter()
            .filter(|row| row.state == "staged")
            .map(|row| row.item)
            .collect())
    }

    fn record(ctx: &mut Ctx, key: &str, head: &str, ids: &[String]) -> Result<(), Failure> {
        let holder = Tell::holder(ctx.conn, key).unwrap_or_else(|why| {
            log::action(&format!(
                "{key}: the push is kept with no session: it could not be read: {why}"
            ));
            None
        });
        let own = holder.map_or_else(String::new, |one| one.id.to_string());
        let note = serde_json::json!({"sha": head, "ids": ids, "own": own}).to_string();
        keep::Keep::on(ctx.conn).note_put("pushed", key, &note)
    }

    fn fold_and_push(
        &self,
        staged: &keep::Staged,
        branch: &str,
        message: Option<String>,
    ) -> Result<Outcome, Error> {
        let folder = Path::new(&staged.folder);
        let git = self.parts.git;
        let broken = |why| Error::Git(said(why));
        let head_msg = match &message {
            Some(_) => Some(git.message(folder, "HEAD").map_err(broken)?),
            None => None,
        };
        if PushRule::should_amend(
            git.staged(folder).map_err(broken)?,
            message.as_deref(),
            head_msg.as_deref(),
        ) {
            git.amend(folder, message).map_err(broken)?;
        }
        let Some(read) = &staged.read else {
            return Err(Error::Refused("staged read head is missing".into()));
        };
        Ok(match Sent::send(git, folder, branch, read)? {
            Sent::Pushed => Outcome::Pushed,
            Sent::Lost => Outcome::LeaseLost,
            Sent::Refused(words) => Outcome::Refused(words),
        })
    }
}

#[cfg(test)]
#[path = "tests/push.rs"]
mod tests;
