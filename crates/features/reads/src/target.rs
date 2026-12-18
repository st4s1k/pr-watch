use std::collections::BTreeSet;

use prw_core::config::Settings;
use prw_types::failure::{usage, Failure};
use prw_types::reposlug::RepoSlug;
use prw_types::settings::Repo;
use prw_types::statedir::StateDir;

pub(crate) struct Target {
    pub(crate) repo: Repo,
    pub(crate) commit: Option<String>,
    pub(crate) watched: bool,
}

struct Word<'a> {
    owner: Option<&'a str>,
    name: &'a str,
    commit: Option<&'a str>,
}

impl<'a> Word<'a> {
    fn parse(text: &'a str) -> Result<Word<'a>, Failure> {
        let refused = || usage(format!("{text:?} is not a repo name"));
        let (repo, commit) = match text.split_once('@') {
            Some((repo, commit)) => (repo, Some(commit)),
            None => (text, None),
        };
        let (owner, name) = match repo.split_once('/') {
            Some((owner, name)) => (Some(owner), name),
            None => (None, repo),
        };
        let plain = |part: &str| {
            !part.is_empty()
                && part
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
        };
        if !plain(name) || !owner.is_none_or(plain) {
            return Err(refused());
        }
        if let Some(commit) = commit {
            if commit.is_empty() || !commit.chars().all(|c| c.is_ascii_hexdigit()) {
                return Err(usage(format!("{commit:?} is not a commit")));
            }
        }
        Ok(Word {
            owner,
            name,
            commit,
        })
    }

    fn is(&self, repo: &Repo) -> bool {
        match self.owner {
            None => repo.name.as_str() == self.name,
            Some(owner) => {
                repo.repo.owner().eq_ignore_ascii_case(owner)
                    && repo.repo.name().eq_ignore_ascii_case(self.name)
            }
        }
    }
}

impl Target {
    pub(crate) fn of(state_dir: &StateDir, text: &str) -> Result<Target, Failure> {
        let word = Word::parse(text)?;
        let settings = Settings::of(state_dir);
        let watched = settings.watched();
        let commit = word.commit.map(String::from);
        if let Some(repo) = watched.iter().find(|repo| word.is(repo)) {
            return Ok(Target {
                repo: repo.clone(),
                commit,
                watched: true,
            });
        }
        let places: BTreeSet<(&str, &str)> = watched
            .iter()
            .map(|repo| (repo.host_or_default(), repo.repo.owner()))
            .collect();
        let hosts: BTreeSet<&str> = places.iter().map(|(host, _)| *host).collect();
        let (host, owner) = match (word.owner, places.iter().next()) {
            (Some(owner), _) if hosts.len() == 1 => (hosts.iter().next().copied(), owner),
            (Some(owner), _) => (None, owner),
            (None, Some((host, owner))) if places.len() == 1 => (Some(*host), *owner),
            (None, _) => {
                return Err(usage(format!(
                "{} is not one of your repos, and your repos have no single owner: give owner/repo",
                word.name
            )))
            }
        };
        let host = host.map_or_else(|| settings.github_host(), String::from);
        let slug: RepoSlug = format!("{owner}/{}", word.name)
            .parse()
            .map_err(|_| usage(format!("{text:?} is not a repo name")))?;
        Ok(Target {
            repo: Repo::unwatched(&host, slug),
            commit,
            watched: false,
        })
    }
}

#[cfg(test)]
#[path = "tests/target.rs"]
mod tests;
