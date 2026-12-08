mod ask;
mod behind;
mod faillog;
mod node;
mod query;
mod repo;

pub use node::Node;

use num_traits::ToPrimitive;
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
use prw_core::log;
use prw_core::notify::Notice;
use prw_core::process;
use prw_core::prreads::PrReads;
use prw_core::prwrites::PrWrites;
use prw_core::reach::{reach, Reach};
use prw_store::keep;
use prw_types::failure::{usage, Failure};
use prw_types::prkey::PrKey;
use prw_types::settings;
use prw_types::statedir::StateDir;

use self::faillog::Faillog;
use self::repo::{Got, Repo, Timed};

const LIMIT_SECS: u64 = 240;

fn limit() -> Duration {
    let secs = std::env::var("PRW_REPO_LIMIT_SECS")
        .ok()
        .and_then(|secs| secs.parse().ok());
    Duration::from_secs(secs.unwrap_or(LIMIT_SECS))
}

fn waits(why: &str) -> bool {
    matches!(reach(why), Reach::Turned | Reach::Offline)
}

fn numbers_of(keys: &[String], repo: &settings::Repo) -> Vec<prw_types::PrNumber> {
    keys.iter()
        .filter_map(|key| PrKey::number_in(key, &repo.name))
        .collect()
}

fn teams_by_host(
    reads: &dyn PrReads,
    repos: &[settings::Repo],
) -> HashMap<String, Option<Vec<String>>> {
    let mut teams = HashMap::new();
    for repo in repos {
        if teams.contains_key(&repo.host) {
            continue;
        }
        let slugs = match reads.my_teams(repo) {
            Ok(slugs) => Some(slugs),
            Err(why) => {
                let host = if repo.host.is_empty() {
                    "github.com"
                } else {
                    repo.host.as_str()
                };
                log::action(&format!("{host}: team asks not read ({why})"));
                None
            }
        };
        teams.insert(repo.host.clone(), slugs);
    }
    teams
}

fn read_all(
    github: Option<(&dyn PrReads, &dyn PrWrites)>,
    repos: &[settings::Repo],
    known: &[Vec<prw_types::PrNumber>],
    again: &[String],
) -> Vec<(Timed, Result<Got, Error>)> {
    let Some((reads, writes)) = github else {
        return Vec::new();
    };
    let limit = limit();
    let teams = teams_by_host(reads, repos);
    thread::scope(|scope| {
        let tasks: Vec<_> = repos
            .iter()
            .zip(known)
            .map(|(repo, known)| {
                let wanted = [known.clone(), numbers_of(again, repo)].concat();
                let mine = teams.get(&repo.host).and_then(Option::as_deref);
                scope.spawn(move || {
                    Repo::new(reads, writes, repo, limit)
                        .with_teams(mine)
                        .read(&wanted)
                })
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

#[derive(Default)]
pub struct Repos {
    pub found: Vec<Picture>,
    before: HashMap<String, Picture>,
    pub timed: Vec<RepoRead>,
    pub failed: Vec<(String, String)>,
    pub skipped: Vec<(String, String)>,
    stuck: Vec<(String, String)>,
    worked: Vec<String>,
    pub seen: HashSet<String>,
    pub names: Vec<(prw_types::GitLogin, String)>,
    unread: Vec<(String, prw_types::PrNumber, String)>,
    main: Vec<Notice>,
}

impl Repos {
    pub fn read(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        repos: &[settings::Repo],
        github: Option<(&dyn PrReads, &dyn PrWrites)>,
    ) -> Result<Repos, Failure> {
        let open = PullRequest::open_keys(ctx)?;
        let known: Vec<Vec<prw_types::PrNumber>> =
            repos.iter().map(|repo| numbers_of(&open, repo)).collect();
        let again = ctx.merged_to_read_again(Settings::of(state_dir).merged_keep())?;
        let reads = read_all(github, repos, &known, &again);
        if process::is_halted() {
            return Err(usage("the check was stopped at its limit"));
        }
        let mut read = Repos::default();
        for ((repo, known), (took, one)) in repos.iter().zip(&known).zip(reads) {
            if !known.is_empty() {
                read.seen.insert(repo.name.to_string());
            }
            read.add(ctx, repo, known, took, one);
        }
        Ok(read)
    }

    fn add(
        &mut self,
        ctx: &mut Ctx,
        repo: &settings::Repo,
        known: &[prw_types::PrNumber],
        took: Timed,
        read: Result<Got, Error>,
    ) {
        let mut one = RepoRead {
            name: repo.name.to_string(),
            start: took.start,
            end: took.end,
            error: None,
            skipped: None,
            prs: 0,
            calls: took.calls,
        };
        match read {
            Ok(got) => {
                one.prs = got.pictures.len();
                self.take(repo.name.as_str(), got);
                if let Some(line) = Faillog::of(repo.name.as_str()).worked(ctx.conn) {
                    log::action(&line);
                    self.worked.push(repo.name.to_string());
                }
            }
            Err(why) => {
                let why = why.to_string();
                let waits = waits(&why);
                if let Some((line, still)) =
                    Faillog::of(repo.name.as_str()).failed(ctx.conn, &why, ctx.now)
                {
                    log::action(&line);
                    if waits && still {
                        self.stuck.push((repo.name.to_string(), line));
                    }
                }
                self.unread.extend(
                    known
                        .iter()
                        .map(|number| (repo.name.to_string(), *number, why.clone())),
                );
                if waits {
                    self.skipped.push((repo.name.to_string(), why.clone()));
                    one.skipped = Some(why);
                } else {
                    one.error = Some(why.clone());
                    self.failed.push((repo.name.to_string(), why));
                }
            }
        }
        self.timed.push(one);
    }

    fn take(&mut self, repo: &str, got: Got) {
        self.found.extend(got.pictures);
        self.names.extend(got.names);
        for (number, why) in got.cut {
            log::action(&format!(
                "{repo}#{number}: {why}: it waits for the next check"
            ));
            self.unread.push((repo.to_string(), number, why));
        }
    }

    pub fn finish(&mut self, ctx: &mut Ctx, repos: &[settings::Repo], reads: Option<&dyn PrReads>) {
        self.before = self
            .found
            .iter()
            .filter_map(|picture| {
                let facts = keep::Keep::on(ctx.conn).picture(PR, &picture.key).ok()??;
                Some((picture.key.clone(), serde_json::from_str(&facts).ok()?))
            })
            .collect();
        self.keep_unread();
        ctx.mute_settled(&mut self.found);
        self.found
            .iter_mut()
            .for_each(|picture| picture.settle_closed(ctx.conn));
        ctx.round(repos, &self.unread_repos(), &mut self.found)
            .run(Place::Read);
        self.main = reads
            .map(|reads| crate::mainred::check(reads, ctx.conn, repos, ctx.now))
            .unwrap_or_default();
        ctx.round(repos, &self.unread_repos(), &mut self.found)
            .run(Place::Base);
    }

    pub fn unread_repos(&self) -> Vec<(String, String)> {
        self.failed.iter().chain(&self.skipped).cloned().collect()
    }

    fn keep_unread(&mut self) {
        for picture in &mut self.found {
            let Some(before) = self.before.get(&picture.key) else {
                continue;
            };
            if picture.flags.unsure {
                picture.main_diff.conflicts = before.main_diff.conflicts;
            }
            if picture.team_ask.unread {
                picture.team_ask.team_requested = before.team_ask.team_requested;
            }
        }
    }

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
            .map(|call| (call.end - call.start).to_f64().unwrap_or_default() / 1000.0)
            .sum();
        let ticket_of = |key: &str| {
            let read = self.found.iter().find(|picture| picture.key == key);
            read.and_then(|picture| picture.ticket.as_ref())
                .map_or_else(String::new, ToString::to_string)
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
            stuck: self.stuck,
            worked: self.worked,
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
