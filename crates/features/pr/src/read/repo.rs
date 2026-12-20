use std::collections::{HashMap, HashSet};
use std::time::Duration;

use crate::check::Call;
use crate::compare::KeptCompare;
use crate::picture::Picture;
use prw_core::githost::remotepr::RemotePr;
use prw_core::githost::{GitHost, Keyed, MainRuns, Note, Outdated, PrBatch, RepoProbe};
use prw_core::log;
use prw_core::reach::Reach;
use prw_core::HostError;
use prw_types::clock;
use prw_types::clocks::Clock;
use prw_types::commitsha::CommitSha;
use prw_types::prkey::{PrKey, PrNumber};
use prw_types::settings;
use prw_types::GitLogin;
use prw_types::TicketKey;

use super::ask::Ask;
use super::behind::Behind;
use super::hostgate::ProbeGuard;
use super::node::Node;
use super::probe::{ProbePlan, RepoProbeCache, RepoStamp};
use crate::Error;

const PR_BATCHES_AT_ONCE: usize = 3;

#[derive(Default)]
pub struct Timed {
    pub start: i64,
    pub end: i64,
    pub calls: Vec<Call>,
    pub probe_failed: bool,
}

#[derive(Default)]
pub struct Got {
    pub pictures: Vec<Picture>,
    pub names: Vec<(GitLogin, String)>,
    pub cut: Vec<(PrNumber, String)>,
    pub main_sha: Option<CommitSha>,
    pub branches: Vec<String>,
    pub main_runs: MainRuns,
    pub main_runs_unchanged: bool,
    pub new_signs: Vec<(PrNumber, String)>,
    pub ended_signs: Vec<PrNumber>,
    pub next_stamp: Option<RepoStamp>,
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

enum WarmJob<'b> {
    Doc(&'b [PrNumber], &'b [TicketKey]),
    Prs(&'b [PrNumber]),
    Branches(&'b [TicketKey]),
}

enum WarmOut {
    Doc(prw_core::githost::RepoDocument),
    Prs(PrBatch),
    Branches(Vec<String>),
}

struct ColdFetch {
    open: Vec<PrNumber>,
    branches: Vec<String>,
    main_runs: MainRuns,
    batches: Vec<PrBatch>,
}

pub struct Repo<'a> {
    host: &'a dyn GitHost,
    target: &'a settings::Repo,
    limit: Duration,
    teams: Option<&'a [String]>,
    ticket_keys: &'a [TicketKey],
    clock: Option<&'a dyn Clock>,
    kept: Option<&'a HashMap<String, KeptCompare>>,
    merged: &'a [PrNumber],
    probe_cache: Option<&'a RepoProbeCache>,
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
            merged: &[],
            probe_cache: None,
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

    #[must_use]
    pub fn with_merged(mut self, merged: &'a [PrNumber]) -> Self {
        self.merged = merged;
        self
    }

    #[must_use]
    pub fn with_probe_cache(mut self, cache: &'a RepoProbeCache) -> Self {
        self.probe_cache = Some(cache);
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
        let done = match self.probe_cache.filter(|cache| cache.is_warm()) {
            Some(cache) => self.read_warm(known, cache, &mut ask, probe, &mut timed.probe_failed),
            None => self.read_cold(known, &mut ask, probe),
        };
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

    fn dedup(numbers: &[PrNumber], skip: &[PrNumber]) -> Vec<PrNumber> {
        let mut seen: HashSet<PrNumber> = skip.iter().copied().collect();
        let mut out = Vec::new();
        for &number in numbers {
            if seen.insert(number) {
                out.push(number);
            }
        }
        out
    }

    fn fetch_batches(
        &self,
        known: &[PrNumber],
        ask: &mut Ask<'_>,
        probe: Option<ProbeGuard<'_>>,
    ) -> Result<ColdFetch, Error> {
        let deduped = Self::dedup(known, &[]);
        let (doc, mut batches) = self.fetch_known(&deduped, ask, probe)?;
        batches.insert(0, doc.batch);
        let open = doc.open;
        let new_numbers = Self::dedup(&open, &deduped);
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
        Ok(ColdFetch {
            open,
            branches: doc.branches,
            main_runs: doc.main_runs,
            batches,
        })
    }

    fn read_cold(
        &self,
        known: &[PrNumber],
        ask: &mut Ask<'_>,
        probe: Option<ProbeGuard<'_>>,
    ) -> Result<Got, Error> {
        let mut combined = known.to_vec();
        combined.extend_from_slice(self.merged);
        let ColdFetch {
            open,
            branches,
            main_runs,
            batches,
        } = self.fetch_batches(&combined, ask, probe)?;
        let (mut got, mut ran, mut main_branch) = (Got::default(), Vec::new(), String::new());
        got.branches = branches;
        got.main_runs = main_runs;
        self.take_batches(batches, None, &mut got, &mut ran, &mut main_branch);
        self.finish_behind(&mut got, &ran, &main_branch, ask)?;
        got.next_stamp = Some(RepoStamp {
            pushed_at: None,
            open: RepoStamp::sorted_open(&open),
            ticket_keys: RepoStamp::sorted_keys(self.ticket_keys),
            branches: got.branches.clone(),
            main_runs: String::new(),
            teams: RepoStamp::sorted_teams(self.teams),
            force_full: false,
        });
        Ok(got)
    }

    fn read_warm(
        &self,
        known: &[PrNumber],
        cache: &RepoProbeCache,
        ask: &mut Ask<'_>,
        probe_guard: Option<ProbeGuard<'_>>,
        probe_failed: &mut bool,
    ) -> Result<Got, Error> {
        let known_deduped = Self::dedup(known, &[]);
        let merged_deduped = Self::dedup(self.merged, &known_deduped);
        let probed = Self::run_probe(
            &known_deduped,
            &merged_deduped,
            ask,
            probe_guard,
            probe_failed,
        )?;
        let plan = ProbePlan::of(
            cache,
            &probed,
            &known_deduped,
            &merged_deduped,
            self.ticket_keys,
            self.teams,
        );
        let (branches, main_runs, batches) = self.fetch_warm_followups(&plan, ask)?;
        let mut got = Got {
            main_sha: probed.main_sha.clone(),
            branches,
            main_runs,
            main_runs_unchanged: !plan.need_main_runs,
            ..Got::default()
        };
        let mut ran = Vec::new();
        let mut main_branch = probed.main.clone();
        Self::reuse_pictures(&plan, cache, &main_branch, &mut got, &mut ran);
        self.take_batches(batches, Some(&probed), &mut got, &mut ran, &mut main_branch);
        self.finish_behind(&mut got, &ran, &main_branch, ask)?;
        let next_teams = if got.cut.is_empty() {
            RepoStamp::sorted_teams(self.teams)
        } else {
            cache.stamp.as_ref().and_then(|s| s.teams.clone())
        };
        got.next_stamp = Some(RepoStamp {
            pushed_at: Some(probed.pushed_at),
            open: RepoStamp::sorted_open(&probed.open),
            ticket_keys: RepoStamp::sorted_keys(self.ticket_keys),
            branches: got.branches.clone(),
            main_runs: probed.main_runs.fingerprint(),
            teams: next_teams,
            force_full: false,
        });
        Ok(got)
    }

    fn run_probe(
        known: &[PrNumber],
        merged: &[PrNumber],
        ask: &mut Ask<'_>,
        probe_guard: Option<ProbeGuard<'_>>,
        probe_failed: &mut bool,
    ) -> Result<RepoProbe, Error> {
        let out = ask.timed("probe".to_string(), |host, repo, left| {
            host.repo_probe(repo, known, merged, left)
        });
        match (out, probe_guard) {
            (Ok(probed), Some(guard)) => {
                guard.mark_alive();
                if ask.expired() {
                    *probe_failed = true;
                    return Err(ask.timed_out());
                }
                Ok(probed)
            }
            (Ok(probed), None) => {
                if ask.expired() {
                    *probe_failed = true;
                    return Err(ask.timed_out());
                }
                Ok(probed)
            }
            (Err(err), Some(guard)) => {
                *probe_failed = true;
                if err.reach() == Reach::Offline {
                    guard.mark_offline(err.to_string());
                } else {
                    guard.mark_alive();
                }
                Err(err)
            }
            (Err(err), None) => {
                *probe_failed = true;
                Err(err)
            }
        }
    }

    fn fetch_warm_followups(
        &self,
        plan: &ProbePlan,
        ask: &mut Ask<'_>,
    ) -> Result<(Vec<String>, MainRuns, Vec<PrBatch>), Error> {
        if !plan.need_main_runs && !plan.need_branches && plan.need_full.is_empty() {
            return Ok((plan.kept_branches.clone(), MainRuns::default(), Vec::new()));
        }
        let chunks: Vec<&[PrNumber]> = plan.need_full.chunks(PrBatch::SIZE).collect();
        let mut jobs: Vec<(String, WarmJob<'_>)> = Vec::new();
        let mut skip_chunks = 0;
        if plan.need_main_runs {
            let first = chunks.first().copied().unwrap_or(&[]);
            let keys = if plan.need_branches {
                self.ticket_keys
            } else {
                &[]
            };
            jobs.push(("open PRs".to_string(), WarmJob::Doc(first, keys)));
            skip_chunks = 1;
        } else if plan.need_branches {
            jobs.push(("branches".to_string(), WarmJob::Branches(self.ticket_keys)));
        }
        for (at, chunk) in chunks.iter().skip(skip_chunks).enumerate() {
            let first = at * PrBatch::SIZE + 1;
            jobs.push((
                format!("PRs {first}–{}", first + chunk.len() - 1),
                WarmJob::Prs(chunk),
            ));
        }
        let outs = ask.timed_bounded_fail_fast(
            PR_BATCHES_AT_ONCE,
            &jobs,
            |host, repo, job, left| match job {
                WarmJob::Doc(numbers, keys) => host
                    .repo_document(repo, numbers, keys, left)
                    .map(WarmOut::Doc),
                WarmJob::Prs(numbers) => host.prs(repo, numbers, left).map(WarmOut::Prs),
                WarmJob::Branches(keys) => host
                    .branches_within(repo, keys, left)
                    .map(WarmOut::Branches),
            },
        )?;
        if ask.expired() {
            return Err(ask.timed_out());
        }
        let mut branches = plan.kept_branches.clone();
        let mut main_runs = MainRuns::default();
        let mut batches = Vec::new();
        for item in outs {
            match item {
                WarmOut::Doc(doc) => {
                    if plan.need_branches {
                        branches = doc.branches;
                    }
                    main_runs = doc.main_runs;
                    batches.push(doc.batch);
                }
                WarmOut::Prs(batch) => batches.push(batch),
                WarmOut::Branches(found) => branches = found,
            }
        }
        Ok((branches, main_runs, batches))
    }

    fn reuse_pictures(
        plan: &ProbePlan,
        cache: &RepoProbeCache,
        main_branch: &str,
        got: &mut Got,
        ran: &mut Vec<Vec<String>>,
    ) {
        for reused in &plan.reused {
            let Some(kept) = cache.pictures.get(&reused.number) else {
                continue;
            };
            let mut picture = kept.clone();
            if !main_branch.is_empty() {
                picture.main = main_branch.to_string();
            }
            if let Ok(login) = picture.author.parse::<GitLogin>() {
                if let Some(name) = cache.names.get(&login) {
                    got.names.push((login, name.clone()));
                }
            }
            got.pictures.push(picture);
            ran.push(reused.ran.clone());
        }
    }

    fn take_batches(
        &self,
        batches: Vec<PrBatch>,
        probed: Option<&RepoProbe>,
        got: &mut Got,
        ran: &mut Vec<Vec<String>>,
        main_branch: &mut String,
    ) {
        let me = self.target.me.as_ref().map_or("", GitLogin::as_str);
        for batch in batches {
            if main_branch.is_empty() && !batch.main.is_empty() {
                main_branch.clone_from(&batch.main);
            }
            if got.main_sha.is_none() {
                got.main_sha = batch.main_sha;
            }
            for pr in batch.prs {
                let key = pr.key;
                let was_ok_none = matches!(pr.result, Ok(None));
                let Some(pull) = got.pull(pr) else {
                    if was_ok_none {
                        got.ended_signs.push(key);
                    }
                    continue;
                };
                let (mut picture, who) = Node::of(self.target.name.as_str(), me, &pull)
                    .with_teams(self.teams)
                    .picture();
                picture.main.clone_from(main_branch);
                if picture.mine {
                    picture.hide_refused =
                        hide_old_notes(self.host, self.target, &pull, picture.merged);
                }
                if picture.merged || picture.closed || probed.is_none() {
                    got.ended_signs.push(pull.number);
                } else if let Some(sign) = probed.and_then(|p| p.prs.get(&pull.number)) {
                    got.new_signs.push((pull.number, sign.fingerprint()));
                }
                got.pictures.push(picture);
                ran.push(Behind::ran(&pull));
                got.names.extend(who);
            }
        }
    }

    fn finish_behind(
        &self,
        got: &mut Got,
        ran: &[Vec<String>],
        main_branch: &str,
        ask: &mut Ask<'_>,
    ) -> Result<(), Error> {
        let main_tip = got
            .main_sha
            .as_ref()
            .filter(|_| !main_branch.is_empty())
            .map(|sha| (main_branch, sha));
        let mut behind = Behind::of(std::mem::take(&mut got.pictures));
        if let Some(kept) = self.kept {
            behind = behind.with_kept(kept);
        }
        behind.fill_missing(ran);
        if ask.expired() {
            return Err(ask.timed_out());
        }
        behind.fill_tips(main_tip, ask);
        if ask.expired() {
            return Err(ask.timed_out());
        }
        got.pictures = behind.into_pictures();
        Ok(())
    }
}

#[cfg(test)]
#[path = "tests/batch.rs"]
mod tests;
