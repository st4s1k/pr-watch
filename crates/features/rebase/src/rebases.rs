use prw_core::cli::provider::Provider;
use prw_core::git::Git;
use prw_core::githost::GitHost;
use prw_core::log;
use prw_core::notifier::Notifier;
use prw_core::programs::Programs;
use prw_core::sessions::Sessions;
use prw_pr::engine::Ctx;
use prw_pr::lane::{CtxLane, DirectCtx};
use prw_pr::picture::Picture;
use prw_pr::request::PullRequest;
use prw_sessions::launch::Launcher;
use prw_store::checkouts::Checkouts;
use prw_types::failure::{refused, usage, Failure};
use prw_types::prkey::PrKey;
use prw_types::settings::Repo;
use prw_types::statedir::StateDir;

use crate::attempt::Attempt;
use crate::followers::Followers;
use crate::guards::Skip;
use crate::note::Why;
use crate::pushed::Pushed;
use crate::rebase::{By, Ran, Rebase};
use crate::result::Last;
use crate::retarget::Under;
use crate::start::Start;
use crate::turn::{Turn, TAKEN};
use crate::unsaved::Worktree;

#[derive(Clone, Copy)]
pub struct Rebases<'a> {
    pub state_dir: &'a StateDir,
    pub git: &'a dyn Git,
    pub host: &'a dyn GitHost,
    pub sessions: &'a dyn Sessions,
    pub programs: &'a dyn Programs,
    pub claude: &'a dyn Provider,
    pub notifier: &'a dyn Notifier,
}

impl<'a> Rebases<'a> {
    pub(crate) fn checkouts(&self) -> Checkouts<'a> {
        Checkouts::new(self.state_dir, self.git, self.host)
    }

    pub(crate) fn launcher(&self) -> Launcher<'a> {
        Launcher::of(
            self.state_dir,
            self.sessions,
            self.programs,
            self.claude,
            self.notifier,
        )
    }

    pub(crate) fn login<'r>(&self, repo: &'r Repo) -> prw_errors::Login<'r>
    where
        'a: 'r,
    {
        prw_errors::Login {
            state_dir: self.state_dir,
            repo,
            account: self.host,
        }
    }

    pub(crate) fn worktree<'p>(&self, pr: &'p PrKey) -> Worktree<'p>
    where
        'a: 'p,
    {
        Worktree {
            state_dir: self.state_dir,
            pr,
            git: self.git,
            branches: self.host,
        }
    }

    pub fn run(&self, ctx: &mut Ctx, key: &str, by: By) -> Result<Ran, Failure> {
        self.run_under(ctx, key, None, by)
    }

    pub(crate) fn waits(ctx: &Ctx, key: &str) -> Result<Option<String>, Failure> {
        let picture = ctx.picture(key)?;
        let built_on = Rebase::base_of(ctx, &picture)?;
        Self::waits_on(ctx, &picture, built_on.as_ref(), By::Check)
    }

    fn waits_on(
        ctx: &Ctx,
        picture: &Picture,
        built_on: Option<&(String, Picture)>,
        by: By,
    ) -> Result<Option<String>, Failure> {
        let by_check_or_job = matches!(by, By::Check | By::Job);
        let last_due = if by_check_or_job {
            Last::due(ctx, picture)?
        } else {
            true
        };
        let under = match built_on {
            Some((base, _)) => PullRequest::read(ctx, base)?,
            None => None,
        };
        let (under_key, under_holds_branch, under_state_word) = match under {
            Some(one) => (
                Some(one.key().to_string()),
                one.state().holds_the_branch(),
                ctx.word(&one.kept().state),
            ),
            None => (None, false, String::new()),
        };
        Ok(crate::rules::rebase::RebaseRule::waits_reason(
            &crate::rules::rebase::WaitsSnap {
                key: picture.key.clone(),
                by_check_or_job,
                last_due,
                under_key,
                under_holds_branch,
                under_state_word,
            },
        ))
    }

    pub fn run_under(
        &self,
        ctx: &mut Ctx,
        key: &str,
        under: Option<Under>,
        by: By,
    ) -> Result<Ran, Failure> {
        self.run_under_in(&DirectCtx::on(ctx), key, under, by, false)
    }

    pub fn run_under_in(
        &self,
        lane: &impl CtxLane,
        key: &str,
        under: Option<Under>,
        by: By,
        pin_version: bool,
    ) -> Result<Ran, Failure> {
        let ran = self.turn_in(lane, key, under, by, pin_version)?;
        if matches!(ran, Ran::Done(_, "rebased")) {
            Followers::new(*self).move_in(lane, key, by);
        }
        Ok(ran)
    }

    pub(crate) fn skipped_in(
        &self,
        lane: &impl CtxLane,
        picture: &Picture,
        skip: &Skip,
    ) -> Result<Ran, Failure> {
        log::action(&format!("{}: not rebased: {}", picture.key, skip.text));
        Last::skipped_in(lane, self.state_dir, self.sessions, picture, skip)?;
        Ok(Ran::Skipped(skip.text.clone()))
    }

    fn turn_in(
        &self,
        lane: &impl CtxLane,
        key: &str,
        under: Option<Under>,
        by: By,
        pin_version: bool,
    ) -> Result<Ran, Failure> {
        let Some(_turn) = Turn::take(self.state_dir, key, by)? else {
            return Ok(Ran::Waits(TAKEN.into()));
        };
        let (kept, picture, built_on, waits) = lane.read(|ctx| {
            let pr = PullRequest::load(ctx, key)?;
            if !pr.is_rebasing() {
                return Err(refused(format!(
                    "no rebase runs on {key}: it is {}",
                    ctx.word(&pr.kept().state)
                )));
            }
            let kept = pr.into_kept();
            let picture = ctx.fresh_picture(key)?;
            let built_on = Rebase::base_of(ctx, &picture)?;
            let waits = Self::waits_on(ctx, &picture, built_on.as_ref(), by)?;
            Ok((kept, picture, built_on, waits))
        })??;
        if let Some(why) = waits {
            return Ok(Ran::Waits(why));
        }
        let version = pin_version.then_some(kept.version);
        let (repo, pr) = Rebase::repo_of(self.state_dir, key, Some(self.host))?;
        let folder = self
            .worktree(&pr)
            .ensure_in(lane, &repo, &picture)
            .map_err(|why| refused(why.to_string()))?;
        let rebase = Rebase {
            rebases: *self,
            repo: &repo,
            pr: &pr,
            folder: &folder,
            picture: &picture,
        };
        if let Some(skip) = Skip::before(&rebase).map_err(|why| refused(why.to_string()))? {
            if let Some(expected) = version {
                lane.read(|ctx| PullRequest::assert_version(ctx, key, expected))??;
            }
            return self.skipped_in(lane, &picture, &skip);
        }
        let target = match rebase.target_in(
            lane,
            under,
            built_on.as_ref().map(|(k, _)| k.as_str()),
            version,
        )? {
            Ok(target) => target,
            Err(skip) => return self.skipped_in(lane, &picture, &skip),
        };
        let base = target.base.as_str();
        self.checkouts()
            .clone_fetch(&repo, &[base])
            .map_err(usage)?;
        let upstream = format!("refs/remotes/origin/{base}");
        Start::keep_in(
            lane,
            self.git,
            &folder,
            key,
            picture.head_str(),
            &upstream,
            version,
        )?;
        let tried = Attempt::start(self.git, &folder, &upstream, target.since.as_deref())
            .map_err(|why| usage(why.to_string()))?;
        Self::finish_attempt_in(
            lane,
            &rebase,
            &kept.job,
            built_on.as_ref().map(|(other, _)| other.as_str()),
            &target,
            tried,
            version,
        )
    }

    fn finish_attempt_in(
        lane: &impl CtxLane,
        rebase: &Rebase<'_>,
        job: &str,
        built_on: Option<&str>,
        target: &crate::rebase::Target,
        tried: Attempt,
        version: Option<i64>,
    ) -> Result<Ran, Failure> {
        let key = rebase.picture.key.as_str();
        let upstream = format!("refs/remotes/origin/{}", target.base);
        match tried {
            Attempt::Clean => {
                let why = match (&target.under, built_on) {
                    (Some(one), _) if one.base_set => Why::Merged(one.number),
                    (Some(one), _) => Why::Squashed(one.number),
                    (None, Some(other)) => Why::Moved(
                        other
                            .parse::<PrKey>()
                            .map_or(prw_types::PrNumber::default(), |one| one.number()),
                    ),
                    (None, None) => Why::Main,
                };
                let told = Pushed {
                    why,
                    base: (target.base.as_str(), &upstream),
                    since: target.since.as_deref(),
                };
                rebase.ended_in(lane, "rebase", job, Some(&told), version)
            }
            Attempt::Stopped(files) => {
                log::action(&format!(
                    "{key}: the rebase stopped on {}: Conflicts with main",
                    files.join(", ")
                ));
                let (key_s, job_s) = (key.to_string(), job.to_string());
                let answer = lane.write(move |ctx| {
                    if let Some(expected) = version {
                        PullRequest::assert_version(ctx, &key_s, expected)?;
                    }
                    PullRequest::done(ctx, &key_s, "conflict", &job_s)
                })??;
                Ok(Ran::Done(answer, "conflict"))
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/rebases.rs"]
mod tests;
