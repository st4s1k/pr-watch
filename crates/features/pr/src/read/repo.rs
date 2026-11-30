use std::time::{Duration, Instant};

use crate::answer::Pull;
use crate::check::Call;
use crate::picture::Picture;
use prw_core::gh::Failed;
use prw_core::github::{self, Github};
use prw_core::prkey::PrKey;
use prw_core::prwrites::PrWrites;
use prw_core::settings;
use prw_core::{clock, log};
use serde_json::Value;

use super::behind::Behind;
use super::node::Node;
use super::query::{Query, BATCH};
use crate::Error;

#[derive(Default)]
pub struct Timed {
    pub start: i64,
    pub end: i64,
    pub calls: Vec<Call>,
}

#[derive(Default)]
pub struct Got {
    pub pictures: Vec<Picture>,
    pub names: Vec<(String, String)>,
    pub cut: Vec<(u64, String)>,
}

impl Got {
    pub fn pull(&mut self, number: u64, node: &Value) -> Option<Pull> {
        match Pull::read(node) {
            Ok(pull) => Some(pull),
            Err(why) => {
                self.cut
                    .push((number, format!("GitHub's read is cut ({why})")));
                None
            }
        }
    }
}

fn limit_text(limit: Duration) -> String {
    let secs = limit.as_secs();
    if secs.is_multiple_of(60) {
        format!("{} min", secs / 60)
    } else {
        format!("{secs} s")
    }
}

fn hide_old_notes(
    github: &Github,
    repo: &settings::Repo,
    node: &Value,
    merged: bool,
) -> Vec<String> {
    let comments = node["comments"]["nodes"]
        .as_array()
        .map_or(&[][..], Vec::as_slice);
    let key = PrKey::new(&repo.name, node["number"].as_u64().unwrap_or(0));
    let mut refused = Vec::new();
    for id in github::outdated(comments, &repo.me, merged) {
        if let Err(why) = github.minimize(repo, &id).landed() {
            log::action(&format!("{key}: an old note was not hidden: {why}"));
            refused.push(why.to_string());
        }
    }
    refused
}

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

    #[allow(clippy::disallowed_methods)]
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
        let listed = ask("open PRs".into(), Query::of(&repo.repo).open_numbers())?;
        let mut numbers: Vec<u64> = listed
            .lines()
            .filter_map(|line| line.trim().parse().ok())
            .collect();
        for number in known {
            if !numbers.contains(number) {
                numbers.push(*number);
            }
        }
        let (mut got, mut ran) = (Got::default(), Vec::new());
        for (at, batch) in numbers.chunks(BATCH).enumerate() {
            let first = at * BATCH + 1;
            let name = format!("PRs {first}–{}", first + batch.len() - 1);
            let answer = ask(name, Query::of(&repo.repo).graphql(batch))?;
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
                    let Some(pull) = got.pull(*number, node) else {
                        continue;
                    };
                    let (mut picture, who) = Node::of(&repo.name, &repo.me, &pull).picture();
                    picture.main = main.into();
                    if picture.mine {
                        picture.hide_refused = hide_old_notes(github, repo, node, picture.merged);
                    }
                    got.pictures.push(picture);
                    ran.push(Behind::ran(&pull));
                    got.names.extend(who);
                }
            }
        }
        let mut behind = Behind::of(&repo.repo, std::mem::take(&mut got.pictures));
        behind.fill_missing(&ran);
        behind.fill_tips(&mut ask);
        got.pictures = behind.into_pictures();
        Ok(got)
    }
}
