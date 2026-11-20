//! The read of one check: the repos of config.json, read in parallel, and their pictures made ready for the cards.
//! The app runs the check and tells the read when.
mod behind;
mod faillog;
mod node;
mod query;
mod repo;

use prw_core::config::Settings;
use std::collections::{HashMap, HashSet};
use std::thread;
use std::time::Duration;

use crate::check::{Call, JiraStep, RepoRead, Report};
use crate::engine::{Answer, Ctx, PR};
use crate::picture::Picture;
use crate::request::PullRequest;
use crate::Error;
use prw_core::check::Place;
use prw_core::github::Github;
use prw_core::notify::Notice;
use prw_core::prkey::PrKey;
use prw_core::process;
use prw_core::settings;
use prw_core::statedir::StateDir;
use prw_core::wire::{usage, Failure};
use prw_core::{keep, log};

use self::faillog::Faillog;
use self::repo::{Got, Repo, Timed};

const LIMIT_SECS: u64 = 240;

/// The limit of one repo's read: 4 minutes. `PRW_REPO_LIMIT_SECS` shortens it for tests.
fn limit() -> Duration {
    let secs = std::env::var("PRW_REPO_LIMIT_SECS")
        .ok()
        .and_then(|secs| secs.parse().ok());
    Duration::from_secs(secs.unwrap_or(LIMIT_SECS))
}

/// The numbers among `keys` that are `repo`'s.
fn numbers_of(keys: &[String], repo: &settings::Repo) -> Vec<u64> {
    keys.iter()
        .filter_map(|key| PrKey::number_in(key, &repo.name))
        .collect()
}

/// Every repo's read, each with its time. `known` are the numbers of each repo's PRs prw keeps, and the merged PRs of
/// `again` are read once more. The repos are read at the same time, and a read that panics fails alone.
fn read_all(
    github: Option<&Github>,
    repos: &[settings::Repo],
    known: &[Vec<u64>],
    again: &[String],
) -> Vec<(Timed, Result<Got, Error>)> {
    let Some(github) = github else {
        return Vec::new();
    };
    let limit = limit();
    thread::scope(|scope| {
        let tasks: Vec<_> = repos
            .iter()
            .zip(known)
            .map(|(repo, known)| {
                let wanted = [known.clone(), numbers_of(again, repo)].concat();
                scope.spawn(move || Repo::new(github, repo, limit).read(&wanted))
            })
            .collect();
        tasks
            .into_iter()
            .map(|task| {
                task.join()
                    .unwrap_or_else(|_| (Timed::default(), Err(Error::Panicked)))
            })
            .collect()
    })
}

/// What one check read on GitHub.
#[derive(Default)]
pub struct Repos {
    /// Every picture read.
    pub found: Vec<Picture>,
    /// The picture of each of those PRs kept before this check.
    before: HashMap<String, Picture>,
    /// Each repo's read: its time and gh calls.
    pub timed: Vec<RepoRead>,
    /// The repos that could not be read, with why.
    pub failed: Vec<(String, String)>,
    /// The repos prw had read before this check.
    pub seen: HashSet<String>,
    /// The people the PRs name: each login with its name.
    pub names: Vec<(String, String)>,
    /// The PRs prw keeps of a repo that failed, with why.
    unread: Vec<(String, u64, String)>,
    /// Each repo whose main went red or green again.
    main: Vec<Notice>,
    /// None when no repo is watched.
    github: Option<Github>,
}

impl Repos {
    /// Reads `repos` on GitHub, one at a time in parallel. A repo that hangs stops at its limit and fails alone.
    pub fn read(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        repos: &[settings::Repo],
    ) -> Result<Repos, Failure> {
        let github = if repos.is_empty() {
            None
        } else {
            Some(Github::find().map_err(|e| usage(e.to_string()))?)
        };
        let open = PullRequest::open_keys(ctx)?;
        let known: Vec<Vec<u64>> = repos.iter().map(|repo| numbers_of(&open, repo)).collect();
        let again = ctx.merged_to_read_again(Settings::of(state_dir).merged_keep())?;
        let reads = read_all(github.as_ref(), repos, &known, &again);
        // stopped at its limit while it read: it writes and starts nothing more
        if process::is_halted() {
            return Err(usage("the check was stopped at its limit"));
        }
        let mut read = Repos {
            github,
            ..Repos::default()
        };
        for ((repo, known), (took, one)) in repos.iter().zip(&known).zip(reads) {
            if !known.is_empty() {
                read.seen.insert(repo.name.clone());
            }
            read.add(ctx, repo, known, took, one);
        }
        Ok(read)
    }

    /// Adds one repo's read: its pictures and names, or why it failed. The actions log gets a line when a repo starts
    /// to fail, goes on failing or works again.
    fn add(
        &mut self,
        ctx: &mut Ctx,
        repo: &settings::Repo,
        known: &[u64],
        took: Timed,
        read: Result<Got, Error>,
    ) {
        let mut one = RepoRead {
            name: repo.name.clone(),
            start: took.start,
            end: took.end,
            error: None,
            prs: 0,
            calls: took.calls,
        };
        match read {
            Ok(got) => {
                one.prs = got.pictures.len();
                self.found.extend(got.pictures);
                self.names.extend(got.names);
                if let Some(line) = Faillog::of(&repo.name).worked(ctx.conn) {
                    log::action(&line);
                }
            }
            Err(why) => {
                let why = why.to_string();
                if let Some(line) = Faillog::of(&repo.name).failed(ctx.conn, &why, ctx.now) {
                    log::action(&line);
                }
                self.unread.extend(
                    known
                        .iter()
                        .map(|number| (repo.name.clone(), *number, why.clone())),
                );
                one.error = Some(why.clone());
                self.failed.push((repo.name.clone(), why));
            }
        }
        self.timed.push(one);
    }

    /// The rest of the read, which makes the pictures ready for the cards. A note settled as not changed is muted, and
    /// a closed PR's notes are settled. Then the steps that still change a picture run, around the read of main's CI.
    pub fn finish(&mut self, ctx: &mut Ctx, repos: &[settings::Repo]) {
        self.before = self
            .found
            .iter()
            .filter_map(|picture| {
                let facts = keep::Keep::on(ctx.conn).picture(PR, &picture.key).ok()??;
                Some((picture.key.clone(), serde_json::from_str(&facts).ok()?))
            })
            .collect();
        self.keep_conflicts();
        ctx.mute_settled(&mut self.found);
        self.found
            .iter_mut()
            .for_each(|picture| picture.settle_closed(ctx.conn));
        ctx.round(repos, &self.failed, &mut self.found)
            .run(Place::Read);
        self.main = self
            .github
            .as_ref()
            .map(|github| crate::mainred::check(github, ctx.conn, repos, ctx.now))
            .unwrap_or_default();
        ctx.round(repos, &self.failed, &mut self.found)
            .run(Place::Base);
    }

    /// GitHub answers UNKNOWN for a few minutes after a base change: that is no answer, so each such PR keeps the
    /// conflict it had at the last read for what shows it (Rebase now, the conflict comment, the notice) until GitHub
    /// says CONFLICTING or MERGEABLE. The PR's state does not move on it: `Picture::sure` holds it.
    fn keep_conflicts(&mut self) {
        for picture in self.found.iter_mut().filter(|one| one.unsure) {
            if let Some(before) = self.before.get(&picture.key) {
                picture.conflicts = before.conflicts;
            }
        }
    }

    /// What the check of `repos` watched repos did, once the cards are written and Jira is read: `names` kept, each
    /// PR's answer and the Jira step.
    pub fn report(
        self,
        repos: usize,
        names: usize,
        answers: Vec<Answer>,
        jira: JiraStep,
    ) -> Report {
        let calls: Vec<&Call> = self.timed.iter().flat_map(|one| &one.calls).collect();
        let secs = calls
            .iter()
            .map(|call| (call.end - call.start) as f64 / 1000.0)
            .sum();
        let ticket_of = |key: &str| {
            let read = self.found.iter().find(|picture| picture.key == key);
            read.map(|picture| picture.ticket.clone())
                .unwrap_or_default()
        };
        Report {
            repos,
            calls: calls.len(),
            secs,
            names,
            prs: answers
                .into_iter()
                .map(|answer| {
                    let ticket = ticket_of(&answer.key);
                    (answer, ticket)
                })
                .collect(),
            read: self.timed,
            unread: self.unread,
            seen: self.seen,
            failed: self.failed,
            found: self.found,
            before: self.before,
            jira,
            main: self.main,
        }
    }
}

#[cfg(test)]
#[path = "tests/unknown.rs"]
mod tests;
