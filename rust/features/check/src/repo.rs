//! One repo's read: its open PRs' numbers, then GraphQL batches of 10 for those and for the PRs prw keeps that are not
//! open any more (they may be merged or closed). It stops at its limit and fails alone.
use std::time::{Duration, Instant};

use prw_core::gh::{Failed, Gh};
use prw_core::settings::Repo;
use prw_pr::picture::Picture;
use serde_json::Value;

use crate::query::{self, BATCH};
use crate::read;

/// What one repo's read gave.
pub struct Read {
    pub pictures: Vec<Picture>,
    pub names: Vec<(String, String)>,
    /// How long each gh call took.
    pub calls: Vec<Duration>,
}

fn limit_text(limit: Duration) -> String {
    let secs = limit.as_secs();
    if secs.is_multiple_of(60) {
        format!("{} min", secs / 60)
    } else {
        format!("{secs} s")
    }
}

/// Read `repo`; `known` are the numbers of its PRs prw keeps. Err: one line for the check's report.
pub fn read(gh: &Gh, repo: &Repo, known: &[u64], limit: Duration) -> Result<Read, String> {
    let began = Instant::now();
    let mut calls = Vec::new();
    let mut ask = |args: Vec<String>| -> Result<String, String> {
        let left = limit.saturating_sub(began.elapsed());
        match gh.call(&repo.host, &args, left) {
            Ok(reply) => {
                calls.push(reply.took);
                Ok(reply.out)
            }
            Err(Failed::TimedOut) => Err(format!(
                "reading {} took over {}: stopped, tried again at the next check",
                repo.name,
                limit_text(limit)
            )),
            Err(Failed::Said(why)) => Err(format!("reading {} failed: {why}", repo.name)),
        }
    };
    let listed = ask(query::open_numbers(&repo.repo))?;
    let mut numbers: Vec<u64> = listed
        .lines()
        .filter_map(|line| line.trim().parse().ok())
        .collect();
    for number in known {
        if !numbers.contains(number) {
            numbers.push(*number);
        }
    }
    let (mut pictures, mut names) = (Vec::new(), Vec::new());
    for batch in numbers.chunks(BATCH) {
        let answer = ask(query::graphql(&repo.repo, batch))?;
        let body: Value = serde_json::from_str(&answer)
            .map_err(|why| format!("reading {} gave no JSON: {why}", repo.name))?;
        for number in batch {
            let node = &body["data"]["repository"][format!("pr{number}")];
            if node.is_object() {
                let (picture, who) = read::picture(&repo.name, &repo.me, node);
                pictures.push(picture);
                names.extend(who);
            }
        }
    }
    Ok(Read {
        pictures,
        names,
        calls,
    })
}
