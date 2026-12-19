use prw_core::config::Settings;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use std::path::Path;

use crate::carry::Carry;
use crate::lease::Sent;
use crate::local::Local;
use crate::note::PushNote;
use crate::parts::PushParts;
use crate::reword::Reword;
use crate::settleword::SettleWord;
use crate::target::Target;
use crate::yourcall::YourCall;
use crate::Error;
use prw_core::git::said;
use prw_core::log;
use prw_core::table::Who;
use prw_pr::engine::{Answer, Ctx};
use prw_pr::item::ItemEvent;
use prw_pr::items::{ItemRow, PrItem};
use prw_pr::lane::{CtxLane, DirectCtx};
use prw_pr::picture::{Picture, Thread};
use prw_pr::request::PullRequest;
use prw_pr::treeread::TreeRead;
use prw_store::keep::{self, SayEvent, SayMove};
use prw_store::pushoutcome::PushOutcome;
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
    ids: &'a [String],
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

pub const REBASED_FROM: &str = "rebased-from";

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

impl<'a> Push<'a> {
    pub fn of(parts: PushParts<'a>) -> Push<'a> {
        Push { parts }
    }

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
        lane.write(move |ctx| match &why_s {
            Some(text) => keep::Keep::on(ctx.conn).note_put(HOLD, &key_s, text),
            None => keep::Keep::on(ctx.conn).note_del(HOLD, &key_s),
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
            let picture = ctx.picture(key)?;
            let ids = Self::staged_ids(ctx, key)?;
            let message = Reword(key).kept(ctx)?;
            Ok(Some((staged, picture, ids, message)))
        })??;
        let outcome = match read {
            Some((staged, picture, ids, message)) => {
                if picture.branch.is_empty() {
                    return Err(refused(format!(
                        "{key} has no branch kept: nothing to push to"
                    )));
                }
                Target::still_open(self.parts.host, &repo, &pr_key)?;
                if let Some(expected) = version {
                    lane.read(|ctx| PullRequest::assert_version(ctx, key, expected))??;
                }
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
                        ids: &ids,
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

    fn write_push_outcome_in(lane: &impl CtxLane, info: &OutcomeWrite<'_>) -> Result<(), Failure> {
        let OutcomeWrite {
            key,
            job,
            outcome,
            staged,
            ids,
            pushed,
            version,
        } = *info;
        let why = match outcome {
            Outcome::LeaseLost => "someone pushed to the branch meanwhile; the fixes are unstaged",
            Outcome::Pushed | Outcome::Refused(_) => outcome.reason().unwrap_or_default(),
        };
        let head_s = pushed.map_or_else(String::new, ToString::to_string);
        let staged_read = staged
            .read
            .as_ref()
            .map_or("", prw_types::CommitSha::as_str)
            .to_string();
        let (key_s, job_s, word_s, why_s, ids_c, pushed_c) = (
            key.to_string(),
            job.to_string(),
            outcome.word().to_string(),
            why.to_string(),
            ids.to_vec(),
            pushed.cloned(),
        );
        let level = staged.read != staged.head;
        let lease_lost = *outcome == Outcome::LeaseLost;
        let refused = matches!(outcome, Outcome::Refused(_));
        let pushed_ok = *outcome == Outcome::Pushed;
        lane.write(move |ctx| {
            if let Some(expected) = version {
                PullRequest::assert_version(ctx, &key_s, expected)?;
            }
            Self::keep_outcome(ctx, &key_s, &word_s, &why_s, head_s);
            if let Some(head) = &pushed_c {
                Picture::moved(ctx, &key_s, head, level)?;
                Self::record(ctx, &key_s, head.as_str(), &ids_c)?;
                keep::Keep::on(ctx.conn).note_put(REBASED_FROM, &key_s, &staged_read)?;
            }
            if !refused {
                Self::end_db(ctx, &key_s, &job_s, pushed_ok)?;
            }
            if lease_lost {
                keep::Keep::on(ctx.conn).note_put(LOST, &key_s, &staged_read)?;
                TreeRead::forget(ctx, &key_s)?;
            }
            Ok::<_, Failure>(())
        })?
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
        let own = prw_sessions::tell::Tell::holder(ctx.conn, key)
            .map_or_else(String::new, |one| one.id.to_string());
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
        let reworded = match &message {
            Some(text) => git.message(folder, "HEAD").map_err(broken)? != *text,
            None => false,
        };
        if git.staged(folder).map_err(broken)? || reworded {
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

    fn end_db(ctx: &mut Ctx, key: &str, job: &str, pushed_ok: bool) -> Result<(), Failure> {
        let event = if pushed_ok {
            ItemEvent::Push
        } else {
            ItemEvent::Unstage
        };
        for row in ItemRow::list(ctx, key)?
            .iter()
            .filter(|row| row.state == "staged")
        {
            let moved = PrItem::of(key, &row.item).advance(ctx, event, Who::App, job);
            if let Err(why) = moved {
                log::action(&format!("{key}: item {} stays: {}", row.item, why.line));
            }
        }
        if pushed_ok {
            let carried = SayMove {
                event: SayEvent::Due,
                who: Who::App,
                why: "the push carried it",
            };
            keep::Replies::on(ctx.conn).move_written(ctx.reg, key, &carried, ctx.now)?;
        } else {
            let written = keep::Replies::on(ctx.conn).written(key)?;
            let lost = SayMove {
                event: SayEvent::Drop,
                who: Who::App,
                why: "the push lost its lease",
            };
            keep::Replies::on(ctx.conn).move_written(ctx.reg, key, &lost, ctx.now)?;
            Self::reopen_dropped_comments(ctx, key, &written)?;
        }
        keep::Keep::on(ctx.conn).clear_staged(key)?;
        keep::Keep::on(ctx.conn).note_del(HOLD, key)?;
        if pushed_ok {
            Reword(key).forget(ctx)?;
        }
        Ok(())
    }

    fn reopen_dropped_comments(
        ctx: &mut Ctx,
        key: &str,
        written: &[keep::Reply],
    ) -> Result<(), Failure> {
        for reply in written {
            let note = format!("{key}/{}", reply.thread);
            let mark = keep::Keep::on(ctx.conn)
                .note_get(Thread::SAID_FOR, &note)?
                .unwrap_or_else(|| reply.thread.clone());
            PrItem::of(key, &reply.thread).clear_said(ctx.conn)?;
            Thread::clear_said_for(ctx.conn, key, &reply.thread)?;
            keep::Keep::on(ctx.conn).note_del(Thread::READ, &format!("{key}/{mark}"))?;
        }
        if !written.is_empty() {
            if let Some(session) = prw_sessions::tell::Tell::holder(ctx.conn, key) {
                prw_sessions::tell::Tell::of(session.id.as_str(), key).forget_told(ctx.conn)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "tests/push.rs"]
mod tests;
