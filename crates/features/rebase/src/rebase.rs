//! Behind main, owned by the app: the PR's worktree rebased on its base's head, pushed with a lease on the head its
//! owner read. A PR built on another of yours follows that one (it waits while that one is behind, in conflict or
//! being pushed, and then moves only its own commits). Clean: done(rebased). A conflict git cannot replay: done(conflict)
//! and the rebase stays stopped for the conflict session.
use prw_core::config::Settings;
use prw_core::prkey::PrKey;
use prw_core::statedir::StateDir;
use std::path::PathBuf;

use prw_core::git::Git;
use prw_core::settings::Repo;
use prw_core::wire::{refused, usage, Failure};
use prw_core::{checkouts, keep, log};
use prw_pr::done;
use prw_pr::engine::{Answer, Ctx};
use prw_pr::picture::Picture;
use prw_pr::pictures::open_keys;
use prw_pr::request::PullRequest;
use prw_push::lease::{self, Leased};

use crate::attempt::{self, Attempt};
use crate::guards::{self, Skip};
use crate::note::Why;
use crate::pushed::{self, Told};
use crate::retarget::Under;
use crate::start;
use crate::{result, retarget, turn, unsaved};

/// The note that keeps the head a rebased PR had before the rebase, for the PRs built on it.
const FROM: &str = prw_push::push::REBASED_FROM;

/// What a rebase came to.
pub enum Ran {
    Done(Answer, &'static str),
    /// Not now: why. The PR is tried again at the next check.
    Waits(String),
    /// Left alone: why. The card says "not rebased" and the PR is tried again once its head or its base moves.
    Skipped(String),
}

/// Who asks for the rebase: the watcher after a check (inside the working hours, one try per head and base, never
/// waiting for another rebase), or a press of Rebase now (whenever it is pressed, and it waits for its turn).
#[derive(Clone, Copy)]
pub enum By {
    Check,
    Press,
}

/// The repo, the git and the parsed key of `key`.
pub fn tools(state_dir: &StateDir, key: &str) -> Result<(Repo, Git, PrKey), Failure> {
    let pr: PrKey = key.parse()?;
    let name = pr.repo();
    let repo = Settings::of(state_dir)
        .repo(name)
        .ok_or_else(|| refused(format!("{name} is not a watched repo")))?;
    Ok((repo, Git::find().map_err(usage)?, pr))
}

/// Run the rebase of `key`, which must be in Behind main with its job.
pub fn run(ctx: &mut Ctx, state_dir: &StateDir, key: &str, by: By) -> Result<Ran, Failure> {
    run_under(ctx, state_dir, key, (None, by))
}

/// The same, for a PR whose base was set to main already: `under` is the merged PR it was on.
pub fn run_under(
    ctx: &mut Ctx,
    state_dir: &StateDir,
    key: &str,
    (under, by): (Option<Under>, By),
) -> Result<Ran, Failure> {
    let pr = PullRequest::load(ctx, key)?;
    if !pr.is_rebasing() {
        return Err(refused(format!(
            "no rebase runs on {key}: it is {}",
            ctx.word(&pr.kept().state)
        )));
    }
    let kept = pr.into_kept();
    let picture = ctx.picture(key)?;
    if matches!(by, By::Check) && !result::due(ctx, &picture) {
        return Ok(Ran::Waits(
            "not rebased, tried at this head and base".into(),
        ));
    }
    let built_on = base_of(ctx, &picture)?;
    if let Some((base, _)) = &built_on {
        if let Some(under) =
            PullRequest::read(ctx, base)?.filter(|one| one.state().holds_the_branch())
        {
            return Ok(Ran::Waits(format!(
                "{key} is built on {base}, which is {} first",
                ctx.word(&under.kept().state).to_lowercase()
            )));
        }
    }
    let Some(_turn) = turn::take(state_dir, by)? else {
        return Ok(Ran::Waits("another rebase runs".into()));
    };
    let (repo, git, pr) = tools(state_dir, key)?;
    let folder = unsaved::ensure(ctx, state_dir, (&repo, &pr), &picture)
        .map_err(|why| refused(why.to_string()))?;
    let place = (
        folder.as_path(),
        picture.branch.as_str(),
        picture.head.as_str(),
    );
    if let Some(skip) =
        guards::before(&git, &repo, &pr, place).map_err(|why| refused(why.to_string()))?
    {
        return skipped(ctx, state_dir, &picture, &skip);
    }
    let under = match (under, &built_on) {
        (Some(one), _) => Some(one),
        (None, None) => retarget::stranded(ctx, state_dir, (&git, &folder), (&repo, &picture))?,
        (None, Some(_)) => None,
    };
    let base = under.as_ref().map_or(&picture.base, |one| &one.default);
    checkouts::clone_fetch(&git, state_dir, &repo, &[base]).map_err(usage)?;
    let upstream = format!("refs/remotes/origin/{base}");
    let since = match (&under, &built_on) {
        (Some(one), _) => retarget::shared(&git, &folder, &picture.head, &one.head),
        (None, Some((base, _))) => {
            keep::note_get(ctx.conn, FROM, base)
                .ok()
                .flatten()
                .filter(|old| {
                    git.run(&folder, &["merge-base", "--is-ancestor", old, "HEAD"])
                        .is_ok()
                })
        }
        (None, None) => None,
    };
    start::keep_now(ctx, &git, &folder, key, (&picture.head, &upstream))?;
    let tried = attempt::start(&git, &folder, &upstream, since.as_deref())
        .map_err(|why| usage(why.to_string()))?;
    match tried {
        Attempt::Clean => {
            let why = match (&under, &built_on) {
                (Some(one), _) => Why::Merged(one.number),
                (None, Some((other, _))) => {
                    Why::Moved(other.parse::<PrKey>().map_or(0, |one| one.number()))
                }
                (None, None) => Why::Main,
            };
            let told = Told {
                why,
                base: (base, &upstream),
                since: since.as_deref(),
            };
            ended(
                ctx,
                (state_dir, &repo),
                &git,
                (&folder, &picture),
                ("rebase", &kept.job, Some(&told)),
            )
        }
        Attempt::Stopped(files) => {
            log::action(&format!(
                "{key}: the rebase stopped on {}: Conflicts with main",
                files.join(", ")
            ));
            let answer = done::apply(ctx, key, "conflict", &kept.job)?;
            Ok(Ran::Done(answer, "conflict"))
        }
    }
}

/// The rebase is left alone: the actions log, the card and the caller say why.
fn skipped(
    ctx: &mut Ctx,
    state_dir: &StateDir,
    picture: &Picture,
    skip: &Skip,
) -> Result<Ran, Failure> {
    log::action(&format!("{}: not rebased: {}", picture.key, skip.text));
    result::skipped(ctx, state_dir, picture, skip)?;
    Ok(Ran::Skipped(skip.text.clone()))
}

/// A rebase that went through (git did it or the conflict session did): pushed with a lease on the head it started
/// from (`start`), never on the picture's, which the check refreshes meanwhile. The job ends with how the push came out.
/// `(kind, job, told)`: the job's kind, `rebase` or `conflict`, its id, and for a rebase how the PR moved (what its
/// comment and its card say). Nothing is pushed when no start head was kept (a
/// job from before PR Watch kept them), when the base moved since the start, while gh posts as another account, or
/// when the repo's check command fails.
pub fn ended(
    ctx: &mut Ctx,
    (state_dir, repo): (&StateDir, &Repo),
    git: &Git,
    (folder, picture): (&PathBuf, &Picture),
    (kind, job, told): (&str, &str, Option<&Told>),
) -> Result<Ran, Failure> {
    let key = picture.key.as_str();
    let Some(from) = start::read(ctx, key) else {
        let why = "no start head was kept for this rebase, so nothing is pushed; the next check rebases again";
        return parked(ctx, key, job, ("no start head", why));
    };
    // Nothing to replay: the branch is level with its base already, so there is nothing to push and nothing to say.
    if kind == "rebase"
        && git
            .run(folder, &["rev-parse", "HEAD"])
            .is_ok_and(|head| head == from.head)
    {
        log::action(&format!("{key}: already on its base"));
        start::clear(ctx, key)?;
        let answer = done::apply(ctx, key, "rebased", job)?;
        return Ok(Ran::Done(answer, "already on its base"));
    }
    if start::base_moved(git, folder, &from) {
        let why = "the base moved while the conflict was solved; the next check rebases again";
        return parked(ctx, key, job, ("base moved", why));
    }
    if !prw_errors::login::confirmed(state_dir, repo) {
        return Ok(Ran::Waits(
            "gh does not post as you: nothing is pushed".into(),
        ));
    }
    let command = Settings::of(state_dir).rebase_check(&repo.name);
    if let Some(skip) = guards::check(&command, folder) {
        return skipped(ctx, state_dir, picture, &skip);
    }
    let pushed = lease::push(git, folder, &picture.branch, &from.head).map_err(|why| {
        log::action(&format!("{key}: push failed: {why}"));
        usage(format!(
            "{key}: the push failed, the next check tries again: {why}"
        ))
    })?;
    let (word, said) = match (pushed, kind) {
        (Leased::Pushed, "rebase") => ("rebased", "rebased"),
        (Leased::Pushed, _) => ("solved", "solved"),
        (Leased::Lost, "rebase") => ("lease_lost", "rebase lease lost"),
        (Leased::Lost, _) => ("lease_lost", "conflict lease lost"),
    };
    if pushed == Leased::Pushed {
        if let Ok(head) = git.run(folder, &["rev-parse", "HEAD"]) {
            lease::moved(ctx, key, &head, true)?;
            if prw_push::local::follow(git, repo, &picture.branch, (&from.head, &head)) {
                log::action(&format!(
                    "{key}: your local branch {} moved to the pushed head",
                    picture.branch
                ));
            }
        }
        keep::note_put(ctx.conn, FROM, key, &from.head)?;
        if let Some(told) = told {
            pushed::after(ctx, (state_dir, repo), (git, folder, picture), told)?;
        }
    } else {
        let meanwhile = "pushed meanwhile: the branch moved on GitHub, nothing was overwritten";
        result::skipped(
            ctx,
            state_dir,
            picture,
            &Skip::new("lease", meanwhile.into()),
        )?;
    }
    log::action(&format!("{key}: {said}"));
    start::clear(ctx, key)?;
    let answer = done::apply(ctx, key, word, job)?;
    Ok(Ran::Done(answer, said))
}

/// Push nothing: the job ends as a lost lease (it asks your user and posts no note). `(said, why)` for the caller and
/// the log.
fn parked(
    ctx: &mut Ctx,
    key: &str,
    job: &str,
    (said, why): (&'static str, &str),
) -> Result<Ran, Failure> {
    log::action(&format!("{key}: {why}"));
    start::clear(ctx, key)?;
    let answer = done::apply(ctx, key, "lease_lost", job)?;
    Ok(Ran::Done(answer, said))
}

/// The open PR of the same repo whose branch is `picture`'s base: the one it is built on.
fn base_of(ctx: &Ctx, picture: &Picture) -> Result<Option<(String, Picture)>, Failure> {
    let pr_key: PrKey = picture.key.parse()?;
    let repo = pr_key.repo();
    for key in open_keys(ctx)? {
        if key == picture.key || PrKey::repo_of(&key) != Some(repo) {
            continue;
        }
        let other = ctx.picture(&key)?;
        if !other.branch.is_empty() && other.branch == picture.base {
            return Ok(Some((key, other)));
        }
    }
    Ok(None)
}
