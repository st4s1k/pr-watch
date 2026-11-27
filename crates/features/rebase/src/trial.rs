use prw_core::config::Settings;
use prw_core::git::Git;
use std::path::Path;

use prw_core::check::Round;
use prw_core::gitcli::GitCli;
use prw_core::github::Github;
use prw_core::prkey::PrKey;
use prw_core::settings::Repo;
use prw_core::statedir::StateDir;
use prw_core::{checkouts, log};
use prw_pr::picture::Picture;
use prw_pr::pictures::Pictures;

use crate::rebase::By;
use crate::turn::Turn;
use crate::unsaved::Worktree;
use crate::Error;

type BaseFacts = (String, u32, String);

pub(crate) struct Trial;

impl Trial {
    pub(crate) fn run(round: &mut Round) {
        let Ok(git) = GitCli::find() else { return };
        let github = match Github::find() {
            Ok(github) => github,
            Err(why) => {
                log::action(&format!("no trial merge: {why}"));
                return;
            }
        };
        let state_dir = round.state_dir;
        let settings = Settings::of(state_dir);
        for picture in Pictures::found(round.found)
            .iter_mut()
            .filter(|one| one.mine && !one.draft && !one.merged && !one.closed)
        {
            let Ok(pr) = picture.key.parse::<PrKey>() else {
                continue;
            };
            let Some(repo) = settings.repo(pr.repo()) else {
                continue;
            };
            match Self::look(&git, &github, state_dir, &repo, picture) {
                Ok(Some((behind, conflicts, base_facts))) => {
                    picture.behind_main = behind;
                    picture.conflicts = conflicts;
                    if let Some((tip, behind_by, forked)) =
                        base_facts.filter(|_| picture.tip.is_empty())
                    {
                        (picture.tip, picture.behind_by, picture.forked) = (tip, behind_by, forked);
                    }
                }
                Ok(None) => {}
                Err(why) => log::action(&format!("{}: no trial merge: {why}", picture.key)),
            }
            let tree = Worktree {
                state_dir,
                pr: &pr,
                git: &git,
                branches: &github,
            };
            let turn = Turn::take(state_dir, By::Check).ok().flatten();
            if turn.is_some() && tree.stopped_at(&picture.head) {
                picture.conflicts = true;
            }
        }
    }

    fn look(
        git: &GitCli,
        github: &Github,
        state_dir: &StateDir,
        repo: &Repo,
        picture: &Picture,
    ) -> Result<Option<(bool, bool, Option<BaseFacts>)>, Error> {
        let clone = checkouts::Checkouts::new(state_dir, git, github)
            .clone_fetch(repo, &[&picture.base, &picture.branch])?;
        if picture.base != git.default_branch(&clone) {
            return Ok(None);
        }
        let base = format!("refs/remotes/origin/{}", picture.base);
        let have = format!("{}^{{commit}}", picture.head);
        if picture.head.is_empty() || git.run(&clone, &["cat-file", "-e", &have]).is_err() {
            return Err(Error::NotFetched);
        }
        let behind = git
            .run(
                &clone,
                &["merge-base", "--is-ancestor", &base, &picture.head],
            )
            .is_err();
        let merges = git.merges(&clone, &base, &picture.head)?;
        let facts = if behind {
            Self::base_facts(git, &clone, &base, &picture.head)
        } else {
            None
        };
        Ok(Some((behind, !merges, facts)))
    }

    fn base_facts(git: &GitCli, clone: &Path, base: &str, head: &str) -> Option<BaseFacts> {
        let short = |what: &str| git.run(clone, &["rev-parse", "--short=7", what]).ok();
        let lacks = git
            .run(clone, &["rev-list", "--count", &format!("{head}..{base}")])
            .ok()?
            .parse()
            .ok()?;
        let forked = git.run(clone, &["merge-base", base, head]).ok()?;
        Some((short(base)?, lacks, short(&forked)?))
    }
}
