use prw_core::config::Settings;
use prw_core::githost::GitHost;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use std::path::Path;

use prw_core::log;
use prw_pr::engine::{Answer, Ctx};
use prw_pr::lane::{CtxLane, DirectCtx};
use prw_pr::picture::Picture;
use prw_pr::readat::ReadAt;
use prw_pr::request::PullRequest;
use prw_push::lease::Leased;
use prw_push::local::Local;
use prw_store::keep;
use prw_store::shell::{Shell, ShellError};
use prw_types::failure::{refused, usage, Failure};
use prw_types::settings::Repo;
use prw_types::CommitSha;

use crate::guards::Skip;
use crate::pushed::Pushed;
use crate::rebases::Rebases;
use crate::result::Last;
use crate::retarget::Under;
use crate::rules::rebase::{EndGateOutcome, RebaseEndSnap, RebaseRule};
use crate::start::Start;

const FROM: &str = prw_push::push::REBASED_FROM;

pub enum Ran {
    Done(Answer, &'static str),
    Waits(String),
    Skipped(String),
}

pub(crate) struct Target {
    pub(crate) under: Option<Under>,
    pub(crate) base: String,
    pub(crate) since: Option<String>,
}

#[derive(Clone, Copy)]
pub enum By {
    Check,
    Job,
    Press,
}

pub struct Rebase<'a> {
    pub rebases: Rebases<'a>,
    pub repo: &'a Repo,
    pub pr: &'a PrKey,
    pub folder: &'a Path,
    pub picture: &'a Picture,
}

impl Rebase<'_> {
    pub(crate) fn short(sha: &str) -> &str {
        sha.get(..7).unwrap_or(sha)
    }

    pub fn repo_of(
        state_dir: &StateDir,
        key: &str,
        account: Option<&dyn GitHost>,
    ) -> Result<(Repo, PrKey), Failure> {
        let pr: PrKey = key.parse()?;
        let name = pr.repo();
        let repo = pr
            .repo_name()
            .and_then(|name| Settings::of(state_dir).repo_with_login(&name, account))
            .ok_or_else(|| refused(format!("{name} is not a watched repo")))?;
        Ok((repo, pr))
    }

    #[cfg(test)]
    pub(crate) fn target(
        &self,
        ctx: &mut Ctx,
        under: Option<Under>,
        built_on: Option<&str>,
    ) -> Result<Target, Failure> {
        self.target_in(&DirectCtx::on(ctx), under, built_on, None)
    }

    pub(crate) fn target_in(
        &self,
        lane: &impl CtxLane,
        under: Option<Under>,
        built_on: Option<&str>,
        version: Option<i64>,
    ) -> Result<Target, Failure> {
        let git = self.rebases.git;
        let under = match (under, built_on) {
            (Some(one), _) => Some(one),
            (None, None) if self.picture.base == git.default_branch(self.folder) => {
                if self.picture.main_diff.conflicts {
                    Under::squashed(self)?
                } else {
                    None
                }
            }
            (None, None) => Under::stranded_in(lane, self, version)?,
            (None, Some(_)) => None,
        };
        let base = under
            .as_ref()
            .map_or(&self.picture.base, |one| &one.default)
            .clone();
        let since = match (&under, built_on) {
            (Some(one), _) => {
                Under::shared(git, self.folder, self.picture.head_str(), one.head.as_str())
            }
            (None, Some(base)) => {
                let base_s = base.to_string();
                lane.read(|ctx| keep::Keep::on(ctx.conn).note_get(FROM, &base_s))?
                    .ok()
                    .flatten()
                    .filter(|old| git.is_ancestor(self.folder, old, "HEAD"))
            }
            (None, None) => None,
        };
        Ok(Target { under, base, since })
    }

    pub(crate) fn skipped_in(&self, lane: &impl CtxLane, skip: &Skip) -> Result<Ran, Failure> {
        log::action(&format!("{}: not rebased: {}", self.picture.key, skip.text));
        Last::skipped_in(
            lane,
            self.rebases.state_dir,
            self.rebases.sessions,
            self.picture,
            skip,
        )?;
        Ok(Ran::Skipped(skip.text.clone()))
    }

    fn stays_here_in(
        &self,
        lane: &impl CtxLane,
        version: Option<i64>,
    ) -> Result<Option<Ran>, Failure> {
        let (rebases, key) = (self.rebases, self.picture.key.as_str());
        let command = Settings::of(rebases.state_dir).rebase_check(&self.repo.name);
        if let Some(skip) = Skip::check(rebases.programs, &command, self.folder) {
            if let Some(expected) = version {
                lane.read(|ctx| PullRequest::assert_version(ctx, key, expected))??;
            }
            return self.skipped_in(lane, &skip).map(Some);
        }
        let target = prw_push::target::Target {
            reads: rebases.host,
            repo: self.repo,
            number: self.pr.number(),
        };
        let Some(why) = target.ended() else {
            return Ok(None);
        };
        log::action(&format!("{key}: {why}"));
        let key_s = key.to_string();
        lane.write(move |ctx| {
            if let Some(expected) = version {
                PullRequest::assert_version(ctx, &key_s, expected)?;
            }
            Start::clear(ctx, &key_s)
        })??;
        Ok(Some(Ran::Waits(why.into())))
    }

    pub fn ended(
        &self,
        ctx: &mut Ctx,
        kind: &str,
        job: &str,
        told: Option<&Pushed>,
    ) -> Result<Ran, Failure> {
        self.ended_in(&DirectCtx::on(ctx), kind, job, told, None)
    }

    pub fn ended_in(
        &self,
        lane: &impl CtxLane,
        kind: &str,
        job: &str,
        told: Option<&Pushed>,
        version: Option<i64>,
    ) -> Result<Ran, Failure> {
        let Rebase {
            rebases,
            repo,
            folder,
            picture,
            ..
        } = *self;
        let git = rebases.git;
        let key = picture.key.as_str();
        let Some(from) = lane.read(|ctx| Start::read(ctx, key))? else {
            let why = "no start head was kept for this rebase, so nothing is pushed; the next check rebases again";
            return Self::parked_in(lane, key, job, "no start head", why, version);
        };
        let from_head: CommitSha = from
            .head
            .parse()
            .map_err(|why: prw_types::commitsha::BadCommitSha| usage(why.to_string()))?;
        let snap = RebaseEndSnap {
            kind: kind.to_string(),
            git_head: (kind == "rebase").then(|| git.head(folder).ok()).flatten(),
            resolved_upstream: git.resolve(folder, &from.upstream),
            start_onto: from.onto.clone(),
            login_confirmed: rebases.login(repo).confirmed(),
            skip_reason: None,
            target_ended_why: None,
            rebase_open: git.rebase_open(folder).ok(),
        };
        let Some(read_at) = ReadAt::of(Some(from_head), version.unwrap_or(0), snap) else {
            let why = "no start head was kept for this rebase, so nothing is pushed; the next check rebases again";
            return Self::parked_in(lane, key, job, "no start head", why, version);
        };
        let (gate_decision, outcome) = RebaseRule::decide_end_gate(&read_at, key);
        match outcome {
            EndGateOutcome::AlreadyOnBase { head } => {
                log::action(&format!("{key}: already on its base"));
                let (key_s, job_s) = (key.to_string(), job.to_string());
                let answer = lane.write(move |ctx| {
                    if let Some(expected) = version {
                        PullRequest::assert_version(ctx, &key_s, expected)?;
                    }
                    Picture::moved(ctx, &key_s, &head, true)?;
                    Shell {
                        reg: ctx.reg,
                        now: ctx.now,
                    }
                    .apply_changes(ctx.conn, &gate_decision.changes)
                    .map_err(ShellError::into_failure)?;
                    PullRequest::done(ctx, &key_s, "rebased", &job_s)
                })??;
                return Ok(Ran::Done(answer, "already on its base"));
            }
            EndGateOutcome::BaseMoved => {
                let why =
                    "the base moved while the conflict was solved; the next check rebases again";
                return Self::parked_in(lane, key, job, "base moved", why, version);
            }
            EndGateOutcome::StillOpen => {
                log::action(&format!("{key}: git could not say the rebase ended"));
                return Ok(Ran::Waits(
                    "git could not say the rebase ended: nothing is pushed".into(),
                ));
            }
            EndGateOutcome::NotSignedIn => {
                return Ok(Ran::Waits(
                    "GitHub token does not post as you: nothing is pushed".into(),
                ));
            }
            EndGateOutcome::Skipped(_)
            | EndGateOutcome::TargetEnded(_)
            | EndGateOutcome::ReadyToPush => {}
        }
        self.push_and_finish_in(lane, kind, job, &read_at, told, version)
    }

    fn push_and_finish_in(
        &self,
        lane: &impl CtxLane,
        kind: &str,
        job: &str,
        read_at: &ReadAt<RebaseEndSnap>,
        told: Option<&Pushed>,
        version: Option<i64>,
    ) -> Result<Ran, Failure> {
        let Rebase {
            rebases,
            folder,
            picture,
            ..
        } = *self;
        let git = rebases.git;
        let key = picture.key.as_str();
        if let Some(ran) = self.stays_here_in(lane, version)? {
            return Ok(ran);
        }
        if let Some(expected) = version {
            lane.read(|ctx| PullRequest::assert_version(ctx, key, expected))??;
        }
        let pushed = Leased::push(git, folder, &picture.branch, &read_at.head).map_err(|why| {
            log::action(&format!("{key}: push failed: {why}"));
            usage(format!(
                "{key}: the push failed, the next check tries again: {why}"
            ))
        })?;
        let lease_outcome = RebaseRule::decide_lease_outcome(pushed, kind);
        let (word, said) = (lease_outcome.word, lease_outcome.said);
        if lease_outcome.pushed_ok {
            self.finish_pushed_in(lane, read_at.head_str(), told, version)?;
        } else {
            let meanwhile = "pushed meanwhile: the branch moved on GitHub, nothing was overwritten";
            Last::skipped_in(
                lane,
                rebases.state_dir,
                rebases.sessions,
                picture,
                &Skip::new("lease", meanwhile.into()),
            )?;
        }
        log::action(&format!("{key}: {said}"));
        let (key_s, job_s) = (key.to_string(), job.to_string());
        let answer = lane.write(move |ctx| {
            if let Some(expected) = version {
                PullRequest::assert_version(ctx, &key_s, expected)?;
            }
            Start::clear(ctx, &key_s)?;
            PullRequest::done(ctx, &key_s, word, &job_s)
        })??;
        Ok(Ran::Done(answer, said))
    }

    fn finish_pushed_in(
        &self,
        lane: &impl CtxLane,
        from_head: &str,
        told: Option<&Pushed>,
        version: Option<i64>,
    ) -> Result<(), Failure> {
        let Rebase {
            rebases,
            repo,
            folder,
            picture,
            ..
        } = *self;
        let git = rebases.git;
        let key = picture.key.as_str();
        rebases.checkouts().pushed(repo);
        let head = git.head(folder).ok();
        if let Some(head) = &head {
            if Local::follow(git, repo, &picture.branch, from_head, head) {
                log::action(&format!(
                    "{key}: your local branch {} moved to the pushed head",
                    picture.branch
                ));
            }
        }
        let (key_s, from_s) = (key.to_string(), from_head.to_string());
        lane.write(move |ctx| {
            if let Some(expected) = version {
                PullRequest::assert_version(ctx, &key_s, expected)?;
            }
            if let Some(head) = &head {
                Picture::moved(ctx, &key_s, head, true)?;
            }
            keep::Keep::on(ctx.conn).note_put(FROM, &key_s, &from_s)
        })??;
        if let Some(told) = told {
            told.after_in(lane, self)?;
        }
        Ok(())
    }

    fn parked_in(
        lane: &impl CtxLane,
        key: &str,
        job: &str,
        said: &'static str,
        why: &str,
        version: Option<i64>,
    ) -> Result<Ran, Failure> {
        log::action(&format!("{key}: {why}"));
        let (key_s, job_s) = (key.to_string(), job.to_string());
        let answer = lane.write(move |ctx| {
            if let Some(expected) = version {
                PullRequest::assert_version(ctx, &key_s, expected)?;
            }
            Start::clear(ctx, &key_s)?;
            PullRequest::done(ctx, &key_s, "lease_lost", &job_s)
        })??;
        Ok(Ran::Done(answer, said))
    }

    pub(crate) fn base_of(
        ctx: &Ctx,
        picture: &Picture,
    ) -> Result<Option<(String, Picture)>, Failure> {
        for key in PullRequest::open_keys(ctx)? {
            let other = ctx.picture(&key)?;
            if other.is_below(picture) {
                return Ok(Some((key, other)));
            }
        }
        Ok(None)
    }
}

#[cfg(test)]
#[path = "tests/rebase.rs"]
mod tests;
