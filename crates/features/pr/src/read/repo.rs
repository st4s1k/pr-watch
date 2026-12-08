use std::time::{Duration, Instant};

use crate::answer::{Batch, Pull};
use crate::check::Call;
use crate::picture::Picture;
use prw_core::github;
use prw_core::log;
use prw_core::process::Failed;
use prw_core::prreads::PrReads;
use prw_core::prwrites::PrWrites;
use prw_types::clock;
use prw_types::prkey::{PrKey, PrNumber};
use prw_types::settings;
use serde_json::Value;

use super::ask::Ask;
use super::behind::Behind;
use super::node::Node;
use super::query::BATCH;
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
    pub names: Vec<(prw_types::GitLogin, String)>,
    pub cut: Vec<(PrNumber, String)>,
}

impl Got {
    pub fn pull(&mut self, number: PrNumber, node: Option<&Value>) -> Option<Pull> {
        let why = match node {
            Some(Value::Null) => return None,
            Some(node) => match Pull::read(node) {
                Ok(pull) => return Some(pull),
                Err(why) => why.to_string(),
            },
            None => format!("no pr{number} key"),
        };
        self.cut
            .push((number, format!("GitHub's read is cut ({why})")));
        None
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
    writes: &dyn PrWrites,
    repo: &settings::Repo,
    node: &Value,
    merged: bool,
) -> Vec<String> {
    let comments = node["comments"]["nodes"]
        .as_array()
        .map_or(&[][..], Vec::as_slice);
    let key = PrKey::new(
        repo.name.clone(),
        PrNumber::new(node["number"].as_u64().unwrap_or(0)),
    );
    let Some(me) = repo.me.as_ref() else {
        return Vec::new();
    };
    let mut refused = Vec::new();
    for id in github::Outdated::ids(comments, me.as_str(), merged) {
        if let Err(why) = writes.minimize(repo, &id).landed() {
            log::action(&format!("{key}: an old note was not hidden: {why}"));
            refused.push(why.to_string());
        }
    }
    refused
}

pub struct Repo<'a> {
    reads: &'a dyn PrReads,
    writes: &'a dyn PrWrites,
    target: &'a settings::Repo,
    limit: Duration,
    teams: Option<&'a [String]>,
}

impl<'a> Repo<'a> {
    pub fn new(
        reads: &'a dyn PrReads,
        writes: &'a dyn PrWrites,
        target: &'a settings::Repo,
        limit: Duration,
    ) -> Repo<'a> {
        Repo {
            reads,
            writes,
            target,
            limit,
            teams: Some(&[]),
        }
    }

    #[must_use]
    pub fn with_teams(mut self, teams: Option<&'a [String]>) -> Self {
        self.teams = teams;
        self
    }

    pub fn read(&self, known: &[PrNumber]) -> (Timed, Result<Got, Error>) {
        let began = clock::begin();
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
        known: &[PrNumber],
        began: Instant,
        calls: &mut Vec<Call>,
    ) -> Result<Got, Error> {
        let (reads, repo, limit) = (self.reads, self.target, self.limit);
        let mut ask = |name: String, asked: Ask| -> Result<String, Error> {
            let left = limit.saturating_sub(began.elapsed());
            let start = clock::wall_ms();
            let answer = asked.of(reads, repo, left);
            calls.push(Call {
                name,
                start,
                end: clock::wall_ms(),
                tries: 1,
            });
            match answer {
                Ok(out) => Ok(out),
                Err(Failed::TimedOut) => Err(Error::TimedOut {
                    repo: repo.name.to_string(),
                    limit: limit_text(limit),
                }),
                Err(Failed::Said(why)) => Err(Error::Failed {
                    repo: repo.name.to_string(),
                    why,
                }),
            }
        };
        let listed = ask("open PRs".into(), Ask::Open)?;
        let mut numbers: Vec<PrNumber> = listed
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
            let answer = ask(name, Ask::Batch(batch.to_vec()))?;
            let batched = Batch::read(&answer).map_err(|why| Error::NoJson {
                repo: repo.name.to_string(),
                why,
            })?;
            for number in batch {
                let node = batched.node(*number);
                let Some(pull) = got.pull(*number, node) else {
                    continue;
                };
                let me = repo.me.as_ref().map_or("", prw_types::GitLogin::as_str);
                let (mut picture, who) = Node::of(repo.name.as_str(), me, &pull)
                    .with_teams(self.teams)
                    .picture();
                picture.main = batched.main().into();
                if let Some(node) = node.filter(|_| picture.mine) {
                    picture.hide_refused = hide_old_notes(self.writes, repo, node, picture.merged);
                }
                got.pictures.push(picture);
                ran.push(Behind::ran(&pull));
                got.names.extend(who);
            }
        }
        let mut behind = Behind::of(std::mem::take(&mut got.pictures));
        behind.fill_missing(&ran);
        behind.fill_tips(&mut ask);
        got.pictures = behind.into_pictures();
        Ok(got)
    }
}

#[cfg(test)]
#[path = "tests/batch.rs"]
mod tests;
