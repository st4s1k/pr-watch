use std::time::Duration;

use crate::check::Call;
use crate::picture::Picture;
use prw_core::githost::remotepr::RemotePr;
use prw_core::githost::{GitHost, Keyed, Note, Outdated, PrBatch};
use prw_core::log;
use prw_core::HostError;
use prw_types::clock;
use prw_types::commitsha::CommitSha;
use prw_types::prkey::{PrKey, PrNumber};
use prw_types::settings;

use super::ask::Ask;
use super::behind::Behind;
use super::node::Node;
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
    pub main_sha: Option<CommitSha>,
}

impl Got {
    pub fn pull(&mut self, pr: Keyed<PrNumber, RemotePr>) -> Option<RemotePr> {
        let error = match pr.result {
            Ok(found) => return found,
            Err(error) => error,
        };
        let why = if let HostError::Garbled { why, .. } = &error {
            why.to_string()
        } else {
            error.to_string()
        };
        self.cut
            .push((pr.key, format!("GitHub's read is cut ({why})")));
        None
    }
}

fn hide_old_notes(
    host: &dyn GitHost,
    repo: &settings::Repo,
    pull: &RemotePr,
    merged: bool,
) -> Vec<String> {
    let notes: Vec<Note<'_>> = pull
        .talk
        .comments
        .nodes
        .iter()
        .map(|comment| Note {
            id: &comment.id,
            by: comment
                .author
                .as_ref()
                .map_or("", |author| author.login.as_str()),
            body: &comment.body,
            hidden: comment.is_minimized,
        })
        .collect();
    let key = PrKey::new(repo.name.clone(), pull.number);
    let Some(me) = repo.me.as_ref() else {
        return Vec::new();
    };
    let mut refused = Vec::new();
    for id in Outdated::ids(&notes, me.as_str(), merged) {
        if let Err(why) = host.minimize(repo, &id).landed() {
            log::action(&format!("{key}: an old note was not hidden: {why}"));
            refused.push(why.to_string());
        }
    }
    refused
}

pub struct Repo<'a> {
    host: &'a dyn GitHost,
    target: &'a settings::Repo,
    limit: Duration,
    teams: Option<&'a [String]>,
}

impl<'a> Repo<'a> {
    pub fn new(host: &'a dyn GitHost, target: &'a settings::Repo, limit: Duration) -> Repo<'a> {
        Repo {
            host,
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
        let _part = tracing::info_span!(
            target: "spans",
            "check.part",
            step = "github",
            part = "repo",
            repo = self.target.name.as_str()
        )
        .entered();
        let mut ask = Ask::new(self.host, self.target, self.limit);
        let mut timed = Timed {
            start: clock::wall_ms(),
            ..Timed::default()
        };
        let done = self.read_with(known, &mut ask);
        timed.end = clock::wall_ms();
        timed.calls = ask.into_calls();
        (timed, done)
    }

    fn read_with(&self, known: &[PrNumber], ask: &mut Ask<'_>) -> Result<Got, Error> {
        let repo = self.target;
        let mut numbers = ask.timed("open PRs".into(), |host, repo, left| {
            host.open_numbers(repo, left)
        })?;
        for number in known {
            if !numbers.contains(number) {
                numbers.push(*number);
            }
        }
        let (mut got, mut ran, mut main_branch) = (Got::default(), Vec::new(), String::new());
        for (at, chunk) in numbers.chunks(PrBatch::SIZE).enumerate() {
            let first = at * PrBatch::SIZE + 1;
            let name = format!("PRs {first}–{}", first + chunk.len() - 1);
            let batch = ask.timed(name, |host, repo, left| host.prs(repo, chunk, left))?;
            if main_branch.is_empty() && !batch.main.is_empty() {
                main_branch = batch.main.clone();
            }
            if got.main_sha.is_none() {
                got.main_sha = batch.main_sha;
            }
            for pr in batch.prs {
                let Some(pull) = got.pull(pr) else {
                    continue;
                };
                let me = repo.me.as_ref().map_or("", prw_types::GitLogin::as_str);
                let (mut picture, who) = Node::of(repo.name.as_str(), me, &pull)
                    .with_teams(self.teams)
                    .picture();
                picture.main.clone_from(&main_branch);
                if picture.mine {
                    picture.hide_refused = hide_old_notes(self.host, repo, &pull, picture.merged);
                }
                got.pictures.push(picture);
                ran.push(Behind::ran(&pull));
                got.names.extend(who);
            }
        }
        let main_tip = got
            .main_sha
            .as_ref()
            .filter(|_| !main_branch.is_empty())
            .map(|sha| (main_branch.as_str(), sha));
        let mut behind = Behind::of(std::mem::take(&mut got.pictures));
        behind.fill_missing(&ran);
        behind.fill_tips(main_tip, ask);
        got.pictures = behind.into_pictures();
        Ok(got)
    }
}

#[cfg(test)]
#[path = "tests/batch.rs"]
mod tests;
