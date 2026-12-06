use prw_core::account::Account;
use prw_core::config::Settings;
use prw_core::gh::Failed;
use prw_core::statedir::StateDir;

use crate::problem::Problem;

fn said(failure: Failed) -> String {
    match failure {
        Failed::TimedOut => "it did not answer in time".into(),
        Failed::Said(why) => why.split_whitespace().collect::<Vec<_>>().join(" "),
    }
}

pub(crate) struct Remote<'a> {
    pub(crate) state_dir: &'a StateDir,
    pub(crate) account: &'a dyn Account,
}

impl Remote<'_> {
    pub(crate) fn problems(&self) -> Vec<Problem> {
        let account = self.account;
        let repos = Settings::of(self.state_dir).watched();
        let mut hosts: Vec<&str> = repos
            .iter()
            .map(prw_core::settings::Repo::host_or_default)
            .collect();
        if hosts.is_empty() {
            hosts.push("github.com");
        }
        hosts.sort_unstable();
        hosts.dedup();
        let mut found = Vec::new();
        let mut out = Vec::new();
        for host in hosts {
            match account.quick_login(host) {
                Ok(login) if !login.trim().is_empty() => out.push(host),
                Ok(_) => found.push(
                    Problem::new(
                        &format!("login:{host}"),
                        format!("gh is not logged in on {host}"),
                    )
                    .with_sign_in(
                        format!("gh:{host}"),
                        format!("gh auth login --hostname {host}"),
                    ),
                ),
                Err(why) if why.is_network() => {}
                Err(why) => found.push(
                    Problem::new(
                        &format!("login:{host}"),
                        format!("gh cannot sign in on {host}: {}", said(why)),
                    )
                    .with_sign_in(
                        format!("gh:{host}"),
                        format!("gh auth login --hostname {host}"),
                    ),
                ),
            }
        }
        let readable: Vec<_> = repos
            .iter()
            .filter(|repo| out.contains(&repo.host_or_default()))
            .collect();
        let misses: Vec<Option<Problem>> = std::thread::scope(|scope| {
            let looks: Vec<_> = readable
                .iter()
                .map(|repo| {
                    scope.spawn(move || {
                        account
                            .quick_repo(repo.host_or_default(), &repo.repo)
                            .err()
                            .map(|why| {
                                Problem::new(
                                    &format!("repo:{}", repo.name),
                                    format!(
                                        "{}: cannot read {} ({})",
                                        repo.name,
                                        repo.repo,
                                        said(why)
                                    ),
                                )
                            })
                    })
                })
                .collect();
            looks
                .into_iter()
                .map(|look| look.join().ok().flatten())
                .collect()
        });
        found.extend(misses.into_iter().flatten());
        found
    }
}

#[cfg(test)]
#[path = "tests/github.rs"]
mod tests;
