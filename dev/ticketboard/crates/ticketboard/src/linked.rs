use std::collections::BTreeMap;
use std::path::Path;
use std::thread;

use crate::clock;
use crate::facts::{Facts, Run};

const AT_ONCE: usize = 4;

pub const DEPLOY_DAYS: i64 = 3;

pub fn host_repo(url: &str) -> String {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .unwrap_or("");
    let parts: Vec<&str> = rest.splitn(4, '/').collect();
    match parts.as_slice() {
        [host, owner, name, tail]
            if [host, owner, name].iter().all(|p| !p.is_empty()) && tail.starts_with("pull/") =>
        {
            format!("{host}/{owner}/{name}")
        }
        _ => String::new(),
    }
}

pub fn followed(state: &str, merged_at: &str, now_ms: i64) -> bool {
    state == "MERGED"
        && clock::parse(merged_at)
            .is_some_and(|secs| now_ms - secs * 1000 < DEPLOY_DAYS * 24 * 3600 * 1000)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Deploy {
    pub state: String,
    pub run: String,
}

pub fn pr_state(state: &str, merged_at: &str, runs: &[Run]) -> Deploy {
    if state != "MERGED" {
        return Deploy {
            state: state.to_lowercase(),
            run: String::new(),
        };
    }
    let after: Vec<&Run> = runs
        .iter()
        .filter(|r| {
            r.workflow.to_lowercase().contains("deploy") && r.created_at.as_str() >= merged_at
        })
        .collect();
    let green = after.iter().rfind(|r| r.conclusion == "success");
    let running = after.iter().find(|r| r.status != "completed");
    let last = green.or(running).or(after.first());
    let state = if green.is_some() {
        "deployed"
    } else if running.is_some() {
        "deploying"
    } else if after.is_empty() {
        "merged"
    } else {
        "deploy failed"
    };
    Deploy {
        state: state.into(),
        run: last.map_or(String::new(), |r| r.url.clone()),
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct LinkedPr {
    pub number: u64,
    pub url: String,
    pub repo: String,
    pub title: String,
    pub base: String,
    pub state: String,
    pub run: String,
}

fn read_key(facts: &dyn Facts, repo: &Path, key: &str, now_ms: i64) -> Option<Vec<LinkedPr>> {
    let mut read = Vec::new();
    for pr in facts.key_prs(repo, key)? {
        let place = host_repo(&pr.url);
        let runs = match followed(&pr.state, &pr.merged_at, now_ms) && !place.is_empty() {
            true => facts.push_runs(&place, &pr.base)?,
            false => Vec::new(),
        };
        let deploy = pr_state(&pr.state, &pr.merged_at, &runs);
        read.push(LinkedPr {
            number: pr.number,
            url: pr.url,
            repo: place.rsplit('/').next().unwrap_or_default().to_string(),
            title: pr.title,
            base: pr.base,
            state: deploy.state,
            run: deploy.run,
        });
    }
    read.sort_by_key(|pr| std::cmp::Reverse(pr.number));
    Some(read)
}

pub fn linked_prs(
    facts: &dyn Facts,
    repo: &Path,
    keys: &[String],
    now_ms: i64,
) -> BTreeMap<String, Vec<LinkedPr>> {
    let mut found = BTreeMap::new();
    for chunk in keys.chunks(AT_ONCE) {
        thread::scope(|scope| {
            let reading: Vec<_> = chunk
                .iter()
                .map(|key| {
                    let read = scope.spawn(move || read_key(facts, repo, key, now_ms));
                    (key, read)
                })
                .collect();
            for (key, read) in reading {
                let prs = read.join().unwrap_or_else(|e| std::panic::resume_unwind(e));
                if let Some(prs) = prs {
                    found.insert(key.clone(), prs);
                }
            }
        });
    }
    found
}

#[cfg(test)]
#[path = "tests/linked.rs"]
mod tests;
