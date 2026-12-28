use std::collections::HashSet;
use std::sync::atomic::{AtomicUsize, Ordering};

use prw_core::config::Settings;
use prw_core::githost::GitHost;
use prw_core::process::Failed;
use prw_core::reach::Reach;
use prw_types::settings::Repo;
use prw_types::statedir::StateDir;

use crate::problem::Problem;

pub(crate) const REPOS_AT_ONCE: usize = 4;

fn said(failure: Failed) -> String {
    match failure {
        Failed::TimedOut => "it did not answer in time".into(),
        Failed::Halted(why) | Failed::Reach { why, .. } | Failed::Said(why) => {
            why.split_whitespace().collect::<Vec<_>>().join(" ")
        }
    }
}

const FIX: &str = "Paste a token in Settings › Accounts.";

#[derive(Default)]
pub(crate) struct RemoteLook {
    pub(crate) problems: Vec<Problem>,
    pub(crate) unreached: HashSet<String>,
}

enum RepoOutcome {
    Ok,
    Unreached(String),
    Problem(Problem),
}

pub(crate) struct Remote<'a> {
    pub(crate) state_dir: &'a StateDir,
    pub(crate) account: &'a dyn GitHost,
}

impl Remote<'_> {
    pub(crate) fn hosts(repos: &[Repo]) -> Vec<&str> {
        let mut hosts: Vec<&str> = repos.iter().map(Repo::host_or_default).collect();
        if hosts.is_empty() {
            hosts.push("github.com");
        }
        hosts.sort_unstable();
        hosts.dedup();
        hosts
    }

    #[cfg(test)]
    pub(crate) fn problems(&self) -> Vec<Problem> {
        self.look().problems
    }

    pub(crate) fn look(&self) -> RemoteLook {
        let account = self.account;
        let repos = Settings::of(self.state_dir).watched();
        let hosts = Self::hosts(&repos);
        let mut found = Vec::new();
        let mut unreached = HashSet::new();
        let mut out = Vec::new();
        for host in hosts {
            match account.quick_login(host) {
                Ok(Some(_)) => out.push(host),
                Ok(None) => found.push(
                    Problem::new(&format!("login:{host}"), format!("Not signed in on {host}"))
                        .with_fix(FIX),
                ),
                Err(why) if why.is_network() => {
                    unreached.insert(format!("login:{host}"));
                    for repo in repos.iter().filter(|repo| repo.host_or_default() == host) {
                        unreached.insert(format!("repo:{}", repo.name));
                    }
                }
                Err(why) if why.reach() == Reach::Turned => found.push(
                    Problem::new(
                        &format!("login:{host}"),
                        format!("GitHub could not be asked on {host}: {}", said(why)),
                    )
                    .with_fix(""),
                ),
                Err(why) => found.push(
                    Problem::new(
                        &format!("login:{host}"),
                        format!("GitHub refused the token on {host}: {}", said(why)),
                    )
                    .with_fix(FIX),
                ),
            }
        }
        let readable: Vec<_> = repos
            .iter()
            .filter(|repo| out.contains(&repo.host_or_default()))
            .collect();
        for outcome in Self::check_repos(account, &readable) {
            match outcome {
                RepoOutcome::Ok => {}
                RepoOutcome::Unreached(id) => {
                    unreached.insert(id);
                }
                RepoOutcome::Problem(problem) => found.push(problem),
            }
        }
        RemoteLook {
            problems: found,
            unreached,
        }
    }

    fn check_repos(account: &dyn GitHost, readable: &[&Repo]) -> Vec<RepoOutcome> {
        if readable.is_empty() {
            return Vec::new();
        }
        let workers = readable.len().min(REPOS_AT_ONCE);
        let next = AtomicUsize::new(0);
        let mut indexed: Vec<(usize, RepoOutcome)> = std::thread::scope(|scope| {
            let tasks: Vec<_> = (0..workers)
                .map(|_| {
                    let next = &next;
                    scope.spawn(move || {
                        let mut batch = Vec::new();
                        loop {
                            let idx = next.fetch_add(1, Ordering::Relaxed);
                            let Some(repo) = readable.get(idx) else {
                                break;
                            };
                            let outcome =
                                match account.quick_repo(repo.host_or_default(), &repo.repo) {
                                    Ok(()) => RepoOutcome::Ok,
                                    Err(why) if why.is_network() => {
                                        RepoOutcome::Unreached(format!("repo:{}", repo.name))
                                    }
                                    Err(why) => RepoOutcome::Problem(Problem::new(
                                        &format!("repo:{}", repo.name),
                                        format!(
                                            "{}: cannot read {} ({})",
                                            repo.name,
                                            repo.repo,
                                            said(why)
                                        ),
                                    )),
                                };
                            batch.push((idx, outcome));
                        }
                        batch
                    })
                })
                .collect();
            tasks
                .into_iter()
                .flat_map(|task| task.join().unwrap_or_default())
                .collect()
        });
        indexed.sort_by_key(|(idx, _)| *idx);
        indexed.into_iter().map(|(_, outcome)| outcome).collect()
    }
}

#[cfg(test)]
#[path = "tests/github.rs"]
mod tests;
