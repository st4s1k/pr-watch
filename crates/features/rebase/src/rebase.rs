use prw_core::config::Settings;
use prw_core::githost::GitHost;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use std::path::Path;

use prw_core::log;
use prw_pr::engine::{Answer, Ctx};
use prw_pr::picture::Picture;
use prw_pr::request::PullRequest;
use prw_push::lease::Leased;
use prw_push::local::Local;
use prw_store::keep;
use prw_types::failure::{refused, usage, Failure};
use prw_types::settings::Repo;

use crate::guards::Skip;
use crate::pushed::Pushed;
use crate::rebases::Rebases;
use crate::result::Last;
use crate::retarget::Under;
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

    pub(crate) fn target(
        &self,
        ctx: &mut Ctx,
        under: Option<Under>,
        built_on: Option<&str>,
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
            (None, None) => Under::stranded(ctx, self)?,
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
            (None, Some(base)) => keep::Keep::on(ctx.conn)
                .note_get(FROM, base)
                .ok()
                .flatten()
                .filter(|old| git.is_ancestor(self.folder, old, "HEAD")),
            (None, None) => None,
        };
        Ok(Target { under, base, since })
    }

    pub(crate) fn skipped(&self, ctx: &mut Ctx, skip: &Skip) -> Result<Ran, Failure> {
        log::action(&format!("{}: not rebased: {}", self.picture.key, skip.text));
        Last::skipped(
            ctx,
            self.rebases.state_dir,
            self.rebases.sessions,
            self.picture,
            skip,
        )?;
        Ok(Ran::Skipped(skip.text.clone()))
    }

    pub fn ended(
        &self,
        ctx: &mut Ctx,
        kind: &str,
        job: &str,
        told: Option<&Pushed>,
    ) -> Result<Ran, Failure> {
        let Rebase {
            rebases,
            repo,
            folder,
            picture,
            ..
        } = *self;
        let Rebases {
            state_dir,
            git,
            account,
            programs,
            ..
        } = rebases;
        let key = picture.key.as_str();
        let Some(from) = Start::read(ctx, key) else {
            let why = "no start head was kept for this rebase, so nothing is pushed; the next check rebases again";
            return Self::parked(ctx, key, job, "no start head", why);
        };
        if kind == "rebase" {
            if let Ok(head) = git.head(folder) {
                if head.as_str() == from.head {
                    log::action(&format!("{key}: already on its base"));
                    Picture::moved(ctx, key, &head, true)?;
                    Start::clear(ctx, key)?;
                    let answer = PullRequest::done(ctx, key, "rebased", job)?;
                    return Ok(Ran::Done(answer, "already on its base"));
                }
            }
        }
        if from.base_moved(git, folder) {
            let why = "the base moved while the conflict was solved; the next check rebases again";
            return Self::parked(ctx, key, job, "base moved", why);
        }
        let login = prw_errors::Login {
            state_dir,
            repo,
            account,
        };
        if !login.confirmed() {
            return Ok(Ran::Waits(
                "GitHub token does not post as you: nothing is pushed".into(),
            ));
        }
        let command = Settings::of(state_dir).rebase_check(&repo.name);
        if let Some(skip) = Skip::check(programs, &command, folder) {
            return self.skipped(ctx, &skip);
        }
        let read = from
            .head
            .parse()
            .map_err(|why: prw_types::commitsha::BadCommitSha| usage(why.to_string()))?;
        let pushed = Leased::push(git, folder, &picture.branch, &read).map_err(|why| {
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
            if let Ok(head) = git.head(folder) {
                Picture::moved(ctx, key, &head, true)?;
                if Local::follow(git, repo, &picture.branch, &from.head, &head) {
                    log::action(&format!(
                        "{key}: your local branch {} moved to the pushed head",
                        picture.branch
                    ));
                }
            }
            keep::Keep::on(ctx.conn).note_put(FROM, key, &from.head)?;
            if let Some(told) = told {
                told.after(ctx, self)?;
            }
        } else {
            let meanwhile = "pushed meanwhile: the branch moved on GitHub, nothing was overwritten";
            Last::skipped(
                ctx,
                state_dir,
                rebases.sessions,
                picture,
                &Skip::new("lease", meanwhile.into()),
            )?;
        }
        log::action(&format!("{key}: {said}"));
        Start::clear(ctx, key)?;
        let answer = PullRequest::done(ctx, key, word, job)?;
        Ok(Ran::Done(answer, said))
    }

    fn parked(
        ctx: &mut Ctx,
        key: &str,
        job: &str,
        said: &'static str,
        why: &str,
    ) -> Result<Ran, Failure> {
        log::action(&format!("{key}: {why}"));
        Start::clear(ctx, key)?;
        let answer = PullRequest::done(ctx, key, "lease_lost", job)?;
        Ok(Ran::Done(answer, said))
    }

    pub(crate) fn base_of(
        ctx: &Ctx,
        picture: &Picture,
    ) -> Result<Option<(String, Picture)>, Failure> {
        let pr_key: PrKey = picture.key.parse()?;
        let repo = pr_key.repo();
        for key in PullRequest::open_keys(ctx)? {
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
}

#[cfg(test)]
#[path = "tests/rebase.rs"]
mod tests;
