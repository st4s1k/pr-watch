//! Can gh sign in on each host, and does each watched repo read? One look each, through gh.
use prw_core::config::Settings;
use prw_core::gh::Failed;
use prw_core::github::Github;
use prw_core::statedir::StateDir;

use crate::problem::Problem;

fn said(failure: Failed) -> String {
    match failure {
        Failed::TimedOut => "it did not answer in time".into(),
        Failed::Said(why) => why.split_whitespace().collect::<Vec<_>>().join(" "),
    }
}

/// The probes of GitHub: the login on each host and each watched repo.
pub(crate) struct Remote<'a> {
    pub(crate) state_dir: &'a StateDir,
}

impl Remote<'_> {
    pub(crate) fn problems(&self) -> Vec<Problem> {
        let state_dir = self.state_dir;
        let repos = Settings::of(state_dir).watched();
        let github = match Github::find() {
            Ok(github) => github,
            Err(why) => return vec![Problem::new("gh", why.to_string())],
        };
        let mut hosts: Vec<&str> = repos.iter().map(|repo| repo.host_or_default()).collect();
        if hosts.is_empty() {
            hosts.push("github.com");
        }
        hosts.sort_unstable();
        hosts.dedup();
        let mut found = Vec::new();
        let mut out = Vec::new();
        for host in hosts {
            match github.look(host, &["api", "user", "--jq", ".login"]) {
                Ok(login) if !login.trim().is_empty() => out.push(host),
                Ok(_) => found.push(Problem::new(
                    &format!("login:{host}"),
                    format!("gh is not logged in on {host}"),
                )),
                // No network is a pause, not a problem.
                Err(why) if why.is_network() => {}
                Err(why) => found.push(Problem::new(
                    &format!("login:{host}"),
                    format!("gh cannot sign in on {host}: {}", said(why)),
                )),
            }
        }
        let readable: Vec<_> = repos
            .iter()
            .filter(|repo| out.contains(&repo.host_or_default()))
            .collect();
        let github = &github;
        let misses: Vec<Option<Problem>> = std::thread::scope(|scope| {
            let looks: Vec<_> = readable
                .iter()
                .map(|repo| {
                    scope.spawn(move || {
                        let path = format!("repos/{}", repo.repo);
                        github
                            .look(
                                repo.host_or_default(),
                                &["api", &path, "--jq", ".full_name"],
                            )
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
