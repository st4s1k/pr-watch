//! Can gh sign in on each host, and does each watched repo read? One look each, through gh.
use std::time::Duration;

use prw_core::gh::{Failed, Gh};
use prw_core::settings;

use crate::Problem;

const LIMIT: Duration = Duration::from_secs(15);

fn said(failure: Failed) -> String {
    match failure {
        Failed::TimedOut => "it did not answer in time".into(),
        Failed::Said(why) => why.split_whitespace().collect::<Vec<_>>().join(" "),
    }
}

#[allow(clippy::disallowed_methods)] // stray until github-owner
pub fn problems(state_dir: &std::path::Path) -> Vec<Problem> {
    let repos = settings::watched(state_dir);
    let gh = match Gh::find() {
        Ok(gh) => gh,
        Err(why) => return vec![Problem::new("gh", why)],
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
        let args: Vec<String> = ["api", "user", "--jq", ".login"].map(String::from).to_vec();
        match gh.call(host, &args, LIMIT) {
            Ok(reply) if !reply.out.trim().is_empty() => out.push(host),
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
    let gh = &gh;
    let misses: Vec<Option<Problem>> = std::thread::scope(|scope| {
        let looks: Vec<_> = readable
            .iter()
            .map(|repo| {
                scope.spawn(move || {
                    let args: Vec<String> = vec![
                        "api".into(),
                        format!("repos/{}", repo.repo),
                        "--jq".into(),
                        ".full_name".into(),
                    ];
                    gh.call(repo.host_or_default(), &args, LIMIT)
                        .err()
                        .map(|why| {
                            Problem::new(
                                &format!("repo:{}", repo.name),
                                format!("{}: cannot read {} ({})", repo.name, repo.repo, said(why)),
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
