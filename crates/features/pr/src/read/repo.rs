use std::collections::HashMap;
use std::time::Duration;

use crate::check::Call;
use crate::compare::KeptCompare;
use crate::picture::Picture;
use prw_core::githost::remotepr::RemotePr;
use prw_core::githost::{GitHost, Keyed, MainRuns, Note, Outdated, PrBatch};
use prw_core::log;
use prw_core::reach::Reach;
use prw_core::HostError;
use prw_types::clock;
use prw_types::clocks::Clock;
use prw_types::commitsha::CommitSha;
use prw_types::prkey::{PrKey, PrNumber};
use prw_types::settings;
use prw_types::TicketKey;

use super::ask::Ask;
use super::behind::Behind;
use super::hostgate::ProbeGuard;
use super::node::Node;
use crate::Error;

const PR_BATCHES_AT_ONCE: usize = 3;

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
    pub branches: Vec<String>,
    pub main_runs: MainRuns,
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
    ticket_keys: &'a [TicketKey],
    clock: Option<&'a dyn Clock>,
    kept: Option<&'a HashMap<String, KeptCompare>>,
}

impl<'a> Repo<'a> {
    pub fn new(host: &'a dyn GitHost, target: &'a settings::Repo, limit: Duration) -> Repo<'a> {
        Repo {
            host,
            target,
            limit,
            teams: Some(&[]),
            ticket_keys: &[],
            clock: None,
            kept: None,
        }
    }

    #[must_use]
    pub fn with_teams(mut self, teams: Option<&'a [String]>) -> Self {
        self.teams = teams;
        self
    }

    #[must_use]
    pub fn with_ticket_keys(mut self, keys: &'a [TicketKey]) -> Self {
        self.ticket_keys = keys;
        self
    }

    #[must_use]
    pub fn with_kept(mut self, kept: &'a HashMap<String, KeptCompare>) -> Self {
        self.kept = Some(kept);
        self
    }

    #[must_use]
    pub fn with_clock(mut self, clock: Option<&'a dyn Clock>) -> Self {
        self.clock = clock;
        self
    }

    #[cfg(test)]
    pub fn read(&self, known: &[PrNumber]) -> (Timed, Result<Got, Error>) {
        self.read_probing(known, None)
    }

    pub(super) fn read_probing(
        &self,
        known: &[PrNumber],
        probe: Option<ProbeGuard<'_>>,
    ) -> (Timed, Result<Got, Error>) {
        let _part = tracing::info_span!(
            target: "spans",
            "check.part",
            step = "github",
            part = "repo",
            repo = self.target.name.as_str()
        )
        .entered();
        let mut ask = Ask::new(self.host, self.target, self.limit).with_clock(self.clock);
        let mut timed = Timed {
            start: clock::wall_ms(),
            ..Timed::default()
        };
        let done = self.read_with(known, &mut ask, probe);
        timed.end = clock::wall_ms();
        timed.calls = ask.into_calls();
        (timed, done)
    }

    fn fetch_known(
        &self,
        deduped: &[PrNumber],
        ask: &mut Ask<'_>,
        probe: Option<ProbeGuard<'_>>,
    ) -> Result<(prw_core::githost::RepoDocument, Vec<PrBatch>), Error> {
        enum Job<'b> {
            Doc(&'b [PrNumber]),
            Batch(&'b [PrNumber]),
        }
        enum JobOut {
            Doc(prw_core::githost::RepoDocument),
            Batch(PrBatch),
        }

        let chunks: Vec<&[PrNumber]> = deduped.chunks(PrBatch::SIZE).collect();
        let first_chunk: &[PrNumber] = chunks.first().copied().unwrap_or(&[]);
        let mut jobs = vec![("open PRs".to_string(), Job::Doc(first_chunk))];
        for (at, chunk) in chunks.iter().skip(1).enumerate() {
            let first = (at + 1) * PrBatch::SIZE + 1;
            jobs.push((
                format!("PRs {first}–{}", first + chunk.len() - 1),
                Job::Batch(chunk),
            ));
        }
        let ticket_keys = self.ticket_keys;
        let run = |ask: &mut Ask<'_>, slice: &[(String, Job<'_>)], max_at_once| {
            ask.timed_bounded_fail_fast(max_at_once, slice, |host, repo, job, left| match job {
                Job::Doc(numbers) => host
                    .repo_document(repo, numbers, ticket_keys, left)
                    .map(JobOut::Doc),
                Job::Batch(numbers) => host.prs(repo, numbers, left).map(JobOut::Batch),
            })
        };
        let initial = if let Some(guard) = probe {
            let mut out = match run(ask, &jobs[..1], 1) {
                Ok(first) => {
                    guard.mark_alive();
                    first
                }
                Err(err) => {
                    if err.reach() == Reach::Offline {
                        guard.mark_offline(err.to_string());
                    } else {
                        guard.mark_alive();
                    }
                    return Err(err);
                }
            };
            if ask.expired() {
                return Err(ask.timed_out());
            }
            if jobs.len() > 1 {
                out.extend(run(ask, &jobs[1..], PR_BATCHES_AT_ONCE)?);
            }
            out
        } else {
            run(ask, &jobs, PR_BATCHES_AT_ONCE)?
        };
        if ask.expired() {
            return Err(ask.timed_out());
        }
        let mut doc_out = None;
        let mut batches = Vec::new();
        for item in initial {
            match item {
                JobOut::Doc(doc) => doc_out = Some(doc),
                JobOut::Batch(batch) => batches.push(batch),
            }
        }
        let doc = doc_out
            .ok_or_else(|| Error::failed(self.target.name.to_string(), "no repo document"))?;
        Ok((doc, batches))
    }

    fn fetch_batches(
        &self,
        known: &[PrNumber],
        ask: &mut Ask<'_>,
        probe: Option<ProbeGuard<'_>>,
    ) -> Result<(Vec<String>, MainRuns, Vec<PrBatch>), Error> {
        let mut deduped = Vec::new();
        for number in known {
            if !deduped.contains(number) {
                deduped.push(*number);
            }
        }
        let (doc, mut batches) = self.fetch_known(&deduped, ask, probe)?;
        batches.insert(0, doc.batch);

        let mut new_numbers = Vec::new();
        for number in doc.open {
            if !deduped.contains(&number) && !new_numbers.contains(&number) {
                new_numbers.push(number);
            }
        }
        if !new_numbers.is_empty() {
            let base_count = deduped.len();
            let new_jobs: Vec<(String, &[PrNumber])> = new_numbers
                .chunks(PrBatch::SIZE)
                .enumerate()
                .map(|(at, chunk)| {
                    let first = base_count + at * PrBatch::SIZE + 1;
                    (format!("PRs {first}–{}", first + chunk.len() - 1), chunk)
                })
                .collect();
            let more = ask.timed_bounded_fail_fast(
                PR_BATCHES_AT_ONCE,
                &new_jobs,
                |host, repo, chunk, left| host.prs(repo, chunk, left),
            )?;
            if ask.expired() {
                return Err(ask.timed_out());
            }
            batches.extend(more);
        }
        Ok((doc.branches, doc.main_runs, batches))
    }

    fn read_with(
        &self,
        known: &[PrNumber],
        ask: &mut Ask<'_>,
        probe: Option<ProbeGuard<'_>>,
    ) -> Result<Got, Error> {
        let (branches, main_runs, batches) = self.fetch_batches(known, ask, probe)?;
        let (mut got, mut ran, mut main_branch) = (Got::default(), Vec::new(), String::new());
        got.branches = branches;
        got.main_runs = main_runs;
        for batch in batches {
            if main_branch.is_empty() && !batch.main.is_empty() {
                main_branch.clone_from(&batch.main);
            }
            if got.main_sha.is_none() {
                got.main_sha = batch.main_sha;
            }
            for pr in batch.prs {
                let Some(pull) = got.pull(pr) else {
                    continue;
                };
                let me = self
                    .target
                    .me
                    .as_ref()
                    .map_or("", prw_types::GitLogin::as_str);
                let (mut picture, who) = Node::of(self.target.name.as_str(), me, &pull)
                    .with_teams(self.teams)
                    .picture();
                picture.main.clone_from(&main_branch);
                if picture.mine {
                    picture.hide_refused =
                        hide_old_notes(self.host, self.target, &pull, picture.merged);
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
        if let Some(kept) = self.kept {
            behind = behind.with_kept(kept);
        }
        behind.fill_missing(&ran);
        if ask.expired() {
            return Err(ask.timed_out());
        }
        behind.fill_tips(main_tip, ask);
        if ask.expired() {
            return Err(ask.timed_out());
        }
        got.pictures = behind.into_pictures();
        Ok(got)
    }
}

#[cfg(test)]
#[path = "tests/batch.rs"]
mod tests;
