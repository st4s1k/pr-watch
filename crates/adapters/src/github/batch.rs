use std::time::Duration;

use serde_json::{Map, Value};

use super::checkspage::ChecksPage;
use super::deadline::Deadline;
use super::mainruns::MainRunsAnswer;
use super::pranswer::{DocumentRead, PrAnswer, ProbeRead};
use super::prquery::PrQuery;
use super::{names, GithubApi};
use prw_core::githost::remotepr::Checked;
use prw_core::githost::{CheckRun, MainRuns, PrBatch, RepoDocument, RepoProbe};
use prw_core::HostError as Error;
use prw_types::prkey::PrNumber;
use prw_types::settings::Repo;
use prw_types::ticketkey::TicketKey;

const PROBE_CHUNK_SIZE: usize = 8;

pub(super) struct GithubBatch<'a> {
    pub(super) github: &'a GithubApi,
    pub(super) repo: &'a Repo,
}

impl GithubBatch<'_> {
    fn open_numbers_from(
        &self,
        mut after: Option<String>,
        deadline: &Deadline,
    ) -> Result<Vec<PrNumber>, Error> {
        let mut all = Vec::new();
        for _ in 0..100 {
            let mut extra = Map::new();
            extra.insert(
                "after".into(),
                after.as_deref().map_or(Value::Null, Value::from),
            );
            let out = self.github.graphql_within(
                self.repo,
                PrQuery::open_numbers(),
                extra,
                deadline.next_call()?,
            )?;
            let (page, next) =
                PrAnswer::read_open_page(&out).map_err(|why| GithubApi::garbled(self.repo, why))?;
            all.extend(page);
            let Some(cursor) = next else {
                break;
            };
            after = Some(cursor);
        }
        Ok(all)
    }

    fn read_long_threads(
        &self,
        long: &[PrNumber],
        batch: &mut PrBatch,
        deadline: &Deadline,
    ) -> Result<(), Error> {
        if long.is_empty() {
            return Ok(());
        }
        let query = PrQuery::of(long).reread().text();
        let out =
            self.github
                .graphql_within(self.repo, &query, Map::new(), deadline.next_call()?)?;
        let again = PrAnswer::read(&out)
            .map_err(|why| GithubApi::garbled(self.repo, why))?
            .batch(long);
        for one in again.prs {
            if let Some(at) = batch.prs.iter_mut().find(|old| old.key == one.key) {
                *at = one;
            }
        }
        Ok(())
    }

    fn read_owed_checks(&self, batch: &mut PrBatch, deadline: &Deadline) {
        for one in &mut batch.prs {
            let Ok(Some(pull)) = &mut one.result else {
                continue;
            };
            let Some(head) = pull.head_commit_mut() else {
                continue;
            };
            if let Err(why) = self.owed_checks(one.key, head, deadline) {
                one.result = Err(why);
            }
        }
    }

    pub(super) fn owed_checks(
        &self,
        number: PrNumber,
        head: &mut Checked,
        deadline: &Deadline,
    ) -> Result<(), Error> {
        let query = PrQuery::checks_page(number);
        let mut pages = 1;
        while let Some(cursor) = head.checks_owed() {
            if pages == ChecksPage::MOST {
                return Err(ChecksPage::too_many(&format!("PR {number}")));
            }
            let mut extra = Map::new();
            extra.insert("after".into(), cursor.into());
            let out =
                self.github
                    .graphql_within(self.repo, &query, extra, deadline.next_call()?)?;
            ChecksPage::add(number, head, &out)?;
            pages += 1;
        }
        Ok(())
    }

    fn main_runs_from(
        &self,
        mut runs: MainRunsAnswer,
        deadline: &Deadline,
    ) -> Result<Vec<CheckRun>, Error> {
        for _ in 0..100 {
            let Some(cursor) = runs.next() else {
                return Ok(runs.runs());
            };
            let mut extra = Map::new();
            extra.insert("after".into(), cursor.into());
            let query = PrQuery::runs_page(runs.oid());
            let out =
                self.github
                    .graphql_within(self.repo, &query, extra, deadline.next_call()?)?;
            let page =
                MainRunsAnswer::page(&out).map_err(|why| GithubApi::garbled(self.repo, why))?;
            runs.add(page);
        }
        Err(ChecksPage::too_many("main"))
    }

    pub(super) fn repo_document(
        &self,
        numbers: &[PrNumber],
        ticket_keys: &[TicketKey],
        limit: Duration,
    ) -> Result<RepoDocument, Error> {
        let deadline = Deadline::start(limit);
        let query = PrQuery::document(numbers, ticket_keys);
        let variables = PrQuery::document_variables(ticket_keys);
        let out = self
            .github
            .graphql_within(self.repo, &query, variables, limit)?;
        let read = PrAnswer::read(&out).map_err(|why| GithubApi::garbled(self.repo, why))?;
        let long = read.long_threads(numbers);
        let DocumentRead {
            mut doc,
            next,
            runs,
        } = read
            .document(numbers, ticket_keys.len(), names)
            .map_err(|why| GithubApi::garbled(self.repo, why))?;
        self.read_long_threads(&long, &mut doc.batch, &deadline)?;
        self.read_owed_checks(&mut doc.batch, &deadline);
        doc.main_runs = MainRuns(runs.and_then(|first| self.main_runs_from(first, &deadline)));
        if let Some(cursor) = next {
            doc.open
                .extend(self.open_numbers_from(Some(cursor), &deadline)?);
        }
        Ok(doc)
    }

    pub(super) fn repo_probe(
        &self,
        numbers: &[PrNumber],
        merged: &[PrNumber],
        limit: Duration,
    ) -> Result<RepoProbe, Error> {
        let deadline = Deadline::start(limit);
        let (first, rest) = numbers.split_at(numbers.len().min(PROBE_CHUNK_SIZE));
        let query = PrQuery::probe(first, merged);
        let out =
            self.github
                .graphql_within(self.repo, &query, Map::new(), deadline.next_call()?)?;
        let ProbeRead { mut probe, next } = PrAnswer::read(&out)
            .map_err(|why| GithubApi::garbled(self.repo, why))?
            .probe(first, merged)
            .map_err(|why| GithubApi::garbled(self.repo, why))?;
        for chunk in rest.chunks(PROBE_CHUNK_SIZE) {
            let query = PrQuery::probe_prs(chunk);
            let out =
                self.github
                    .graphql_within(self.repo, &query, Map::new(), deadline.next_call()?)?;
            let more = PrAnswer::read_probe_prs(&out, chunk)
                .map_err(|why| GithubApi::garbled(self.repo, why))?;
            probe.prs.extend(more);
        }
        if let Some(cursor) = next {
            probe
                .open
                .extend(self.open_numbers_from(Some(cursor), &deadline)?);
        }
        Ok(probe)
    }

    pub(super) fn prs(&self, numbers: &[PrNumber], limit: Duration) -> Result<PrBatch, Error> {
        let deadline = Deadline::start(limit);
        let mut all = PrBatch::default();
        for chunk in numbers.chunks(PrBatch::SIZE) {
            let query = PrQuery::of(chunk).text();
            let out =
                self.github
                    .graphql_within(self.repo, &query, Map::new(), deadline.next_call()?)?;
            let read = PrAnswer::read(&out).map_err(|why| GithubApi::garbled(self.repo, why))?;
            let long = read.long_threads(chunk);
            let mut batch = read.batch(chunk);
            self.read_long_threads(&long, &mut batch, &deadline)?;
            self.read_owed_checks(&mut batch, &deadline);
            if all.main.is_empty() && !batch.main.is_empty() {
                all.main = batch.main;
            }
            if all.main_sha.is_none() {
                all.main_sha = batch.main_sha;
            }
            all.prs.extend(batch.prs);
        }
        Ok(all)
    }
}
