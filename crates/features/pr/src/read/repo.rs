//! One repo's read: its open PRs' numbers, then GraphQL batches of 10 for those and for the PRs prw keeps that are not
//! open any more (they may be merged or closed). It stops at its limit and fails alone.
use std::time::{Duration, Instant};

use crate::check::Call;
use crate::picture::Picture;
use prw_core::gh::Failed;
use prw_core::github::{self, Github};
use prw_core::prkey::PrKey;
use prw_core::settings;
use prw_core::{clock, log};
use serde_json::Value;

use super::behind;
use super::query::{self, BATCH};
use crate::Error;

/// When one repo's read ran and its gh calls, whether it came out or not.
#[derive(Default)]
pub struct Timed {
    pub start: i64,
    pub end: i64,
    pub calls: Vec<Call>,
}

/// What one repo's read gave.
pub struct Got {
    pub pictures: Vec<Picture>,
    pub names: Vec<(String, String)>,
}

fn limit_text(limit: Duration) -> String {
    let secs = limit.as_secs();
    if secs.is_multiple_of(60) {
        format!("{} min", secs / 60)
    } else {
        format!("{secs} s")
    }
}

/// Your PR's older notes of PR Watch's kinds are folded away as outdated (all of them once it merged). A refusal is one
/// line in the log; the next check asks again.
fn hide_old_notes(github: &Github, repo: &settings::Repo, node: &Value, merged: bool) {
    let comments = node["comments"]["nodes"]
        .as_array()
        .map_or(&[][..], Vec::as_slice);
    for id in github::outdated(comments, &repo.me, merged) {
        if let Err(why) = github.minimize(repo, &id).landed() {
            log::action(&format!(
                "{}: an old note was not hidden: {why}",
                PrKey::new(&repo.name, node["number"].as_u64().unwrap_or(0))
            ));
        }
    }
}

/// One watched repo, read on GitHub.
pub struct Repo<'a> {
    github: &'a Github,
    repo: &'a settings::Repo,
    limit: Duration,
}

impl<'a> Repo<'a> {
    pub fn new(github: &'a Github, repo: &'a settings::Repo, limit: Duration) -> Repo<'a> {
        Repo {
            github,
            repo,
            limit,
        }
    }

    /// Read the repo; `known` are the numbers of its PRs prw keeps. Err: one line for the check's report. The timing
    /// comes either way.
    #[allow(clippy::disallowed_methods)] // stray until app-root
    pub fn read(&self, known: &[u64]) -> (Timed, Result<Got, Error>) {
        let began = Instant::now();
        let mut timed = Timed {
            start: clock::wall_ms(),
            ..Timed::default()
        };
        let done = self.read_with(known, began, &mut timed.calls);
        timed.end = clock::wall_ms();
        (timed, done)
    }

    fn read_with(
        &self,
        known: &[u64],
        began: Instant,
        calls: &mut Vec<Call>,
    ) -> Result<Got, Error> {
        let (github, repo, limit) = (self.github, self.repo, self.limit);
        let mut ask = |name: String, args: Vec<String>| -> Result<String, Error> {
            let left = limit.saturating_sub(began.elapsed());
            let start = clock::wall_ms();
            let answer = github.read_within(&repo.host, &args, left);
            calls.push(Call {
                name,
                start,
                end: clock::wall_ms(),
                tries: 1,
            });
            match answer {
                Ok(out) => Ok(out),
                Err(Failed::TimedOut) => Err(Error::TimedOut {
                    repo: repo.name.clone(),
                    limit: limit_text(limit),
                }),
                Err(Failed::Said(why)) => Err(Error::Failed {
                    repo: repo.name.clone(),
                    why,
                }),
            }
        };
        let listed = ask("open PRs".into(), query::open_numbers(&repo.repo))?;
        let mut numbers: Vec<u64> = listed
            .lines()
            .filter_map(|line| line.trim().parse().ok())
            .collect();
        for number in known {
            if !numbers.contains(number) {
                numbers.push(*number);
            }
        }
        let (mut pictures, mut names, mut ran) = (Vec::new(), Vec::new(), Vec::new());
        for (at, batch) in numbers.chunks(BATCH).enumerate() {
            let first = at * BATCH + 1;
            let name = format!("PRs {first}–{}", first + batch.len() - 1);
            let answer = ask(name, query::graphql(&repo.repo, batch))?;
            let body: Value = serde_json::from_str(&answer).map_err(|why| Error::NoJson {
                repo: repo.name.clone(),
                why,
            })?;
            let main = body["data"]["repository"]["defaultBranchRef"]["name"]
                .as_str()
                .unwrap_or_default();
            for number in batch {
                let node = &body["data"]["repository"][format!("pr{number}")];
                if node.is_object() {
                    let (mut picture, who) = super::node::picture(&repo.name, &repo.me, node);
                    picture.main = main.into();
                    if picture.mine {
                        hide_old_notes(github, repo, node, picture.merged);
                    }
                    pictures.push(picture);
                    ran.push(behind::ran(node));
                    names.extend(who);
                }
            }
        }
        behind::fill_missing(&mut pictures, &ran);
        for at in 0..pictures.len() {
            // The open PR a picture is built on is named at every check: the readers take 0 as "it merged or closed".
            let sibling = behind::sibling_tip(&pictures, &pictures[at].base);
            pictures[at].base_pr = sibling.as_ref().map_or(0, |(_, number)| *number);
            if behind::wanted(&pictures[at]) {
                let pic = pictures[at].clone();
                let tip = match sibling {
                    Some((tip, _)) => tip,
                    None => ask(
                        format!("{} base", pic.base),
                        behind::tip_args(&repo.repo, &pic.base),
                    )
                    .map(|out| out.trim().to_string())
                    .unwrap_or_default(),
                };
                if tip.is_empty() {
                    continue;
                }
                let compare = behind::compare_args(&repo.repo, &tip, &pic.head);
                if let Ok(out) = ask(format!("{} compare", pic.key), compare) {
                    let (lacks, forked) = behind::compared(&out);
                    pictures[at].behind_by = lacks;
                    pictures[at].forked = forked;
                }
                pictures[at].tip = tip.chars().take(7).collect();
            }
        }
        Ok(Got { pictures, names })
    }
}
