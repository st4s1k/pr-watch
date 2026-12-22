use std::path::Path;
use std::time::Duration;

use serde_json::{json, Map, Value};

use crate::keychain::Keychain;
use prw_core::githost::remotepr::{Checked, Talk};
use prw_core::githost::{
    CheckRun, CommitAuthor, Compared, Detail, Edit, EndedPr, Facts, GitHost, HostComment,
    HostReview, Inline, Keyed, LineComment, MainRuns, MergeMethod, MergedReview, OpenPr, Posted,
    PrBatch, PrState, RepoDocument, RepoProbe, ReviewEvent, RunFilter, RunJob, SignInRefused,
    Standing, Summary, Thread, ThreadTalk, Unread, VisibleRepo, WorkflowRun, Wrote,
};
use prw_core::process::Failed;
use prw_core::reach::Reach;
use prw_core::releasefeed::ReleaseFeed;
use prw_core::tokens::TokenPlace;
use prw_core::HostError as Error;
use prw_types::commitsha::CommitSha;
use prw_types::gitlogin::{BadGitLogin, GitLogin};
use prw_types::prkey::PrNumber;
use prw_types::reposlug::RepoSlug;
use prw_types::settings::Repo;
use prw_types::statedir::StateDir;
use prw_types::ticketkey::TicketKey;

mod account;
mod answer;
mod api;
pub use api::CONNECT_LIMIT;
mod call;
mod checkspage;
mod commentlist;
mod compareanswer;
mod deadline;
mod endedpage;
mod fields;
mod linelist;
mod mainruns;
mod openlist;
mod pagebodies;
mod pause;
mod postedanswer;
mod pr;
mod pranswer;
mod prlist;
mod prquery;
mod releaselist;
mod reviewlist;
mod reviews;
mod runlist;
mod state;
mod threads;
mod threadtalkanswer;
mod tipanswer;
mod viewanswer;
mod visiblelist;
mod wrote;

use account::AccountAnswer;
use api::Api;
use call::Call;
use checkspage::ChecksPage;
use compareanswer::CompareAnswer;
use deadline::Deadline;
use endedpage::EndedPage;
use linelist::LineList;
use mainruns::MainRunsAnswer;
use openlist::OpenList;
use pr::GithubPr;
use pranswer::{DocumentRead, PrAnswer, ProbeRead};
use prlist::{PrList, MINE};
use prquery::PrQuery;
use releaselist::ReleaseList;
use runlist::RunList;
use threads::{RESOLVE, STARTER};
use threadtalkanswer::ThreadTalkAnswer;
use tipanswer::TipAnswer;
use visiblelist::VisibleList;
use wrote::WriteAnswer;

pub(super) const LIMIT: Duration = prw_core::githost::CALL_LIMIT;

const LOOK: Duration = Duration::from_secs(15);

const REPLY: &str = "mutation($thread: ID!, $body: String!) { addPullRequestReviewThreadReply(input: {pullRequestReviewThreadId: $thread, body: $body}) { comment { url } } }";
const LINE: &str = "query($thread: ID!) { node(id: $thread) { __typename ... on PullRequestReviewThread { isResolved \
    comments(last: 50) { nodes { createdAt body author { login } } } } } }";
const MINIMIZE: &str = "mutation($id: ID!) { minimizeComment(input: {subjectId: $id, classifier: OUTDATED}) { minimizedComment { isMinimized } } }";

pub struct GithubApi {
    api: Api,
}

impl GithubApi {
    pub fn new() -> GithubApi {
        GithubApi {
            api: Api::new().unwrap_or_else(|why| panic!("GitHub client: {why:?}")),
        }
    }

    pub fn in_dir(state_dir: &StateDir) -> GithubApi {
        GithubApi {
            api: Api::in_dir(state_dir).unwrap_or_else(|why| panic!("GitHub client: {why:?}")),
        }
    }

    pub fn token_goes_to(host: &str, url: &str) -> bool {
        Api::token_goes_to(host, url)
    }

    fn pr<'a>(&'a self, repo: &'a Repo, number: PrNumber) -> GithubPr<'a> {
        GithubPr {
            github: self,
            repo,
            number,
        }
    }

    fn read(&self, repo: &Repo, path: &str) -> Result<String, Error> {
        self.read_on(&repo.host, path)
    }

    fn read_on(&self, host: &str, path: &str) -> Result<String, Error> {
        self.api.read(host, path, LIMIT).map_err(Error::from_failed)
    }

    fn look(&self, host: &str, path: &str) -> Result<String, Failed> {
        self.within(host, path, LOOK)
    }

    fn within(&self, host: &str, path: &str, limit: Duration) -> Result<String, Failed> {
        self.api.read(host, path, limit)
    }

    fn garbled(repo: &Repo, why: serde_json::Error) -> Error {
        Error::Garbled {
            what: format!("GitHub's answer for {} is no JSON", repo.name),
            why,
        }
    }

    fn graphql_within(
        &self,
        repo: &Repo,
        query: &str,
        extra: Map<String, Value>,
        limit: Duration,
    ) -> Result<String, Error> {
        let mut variables = extra;
        variables.insert("owner".into(), repo.repo.owner().into());
        variables.insert("name".into(), repo.repo.name().into());
        self.ask(&repo.host, query, &Value::Object(variables), limit)
    }

    fn ask(
        &self,
        host: &str,
        query: &str,
        variables: &Value,
        limit: Duration,
    ) -> Result<String, Error> {
        self.api
            .graphql(host, query, variables, limit)
            .map_err(Error::from_failed)
    }

    pub(super) fn write_rest(
        &self,
        repo: &Repo,
        method: &'static str,
        path: &str,
        body: Option<Value>,
    ) -> Wrote {
        match self.api.write(&repo.host, method, path, body, LIMIT) {
            Ok(out) => Wrote::Done(out.trim().to_string()),
            Err(failed) => WriteAnswer::classify(&failed),
        }
    }

    pub(super) fn write_graphql(&self, repo: &Repo, query: &str, variables: &Value) -> Wrote {
        match self.api.mutate(&repo.host, query, variables, LIMIT) {
            Ok(out) => Wrote::Done(out.trim().to_string()),
            Err(failed) => WriteAnswer::classify(&failed),
        }
    }

    pub(super) fn json_id(out: &str) -> String {
        serde_json::from_str::<Value>(out)
            .ok()
            .and_then(|body| {
                body["id"]
                    .as_u64()
                    .map(|id| id.to_string())
                    .or_else(|| body["id"].as_str().map(String::from))
            })
            .unwrap_or_default()
    }

    fn graphql(&self, repo: &Repo, query: &str, number: PrNumber) -> Result<String, Error> {
        let mut extra = Map::new();
        extra.insert("number".into(), number.get().into());
        self.graphql_within(repo, query, extra, LIMIT)
    }

    fn open_numbers_from(
        &self,
        repo: &Repo,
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
            let out =
                self.graphql_within(repo, PrQuery::open_numbers(), extra, deadline.next_call()?)?;
            let (page, next) =
                PrAnswer::read_open_page(&out).map_err(|why| Self::garbled(repo, why))?;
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
        repo: &Repo,
        long: &[PrNumber],
        batch: &mut PrBatch,
        deadline: &Deadline,
    ) -> Result<(), Error> {
        if long.is_empty() {
            return Ok(());
        }
        let query = PrQuery::of(long).reread().text();
        let out = self.graphql_within(repo, &query, Map::new(), deadline.next_call()?)?;
        let again = PrAnswer::read(&out)
            .map_err(|why| Self::garbled(repo, why))?
            .batch(long);
        for one in again.prs {
            if let Some(at) = batch.prs.iter_mut().find(|old| old.key == one.key) {
                *at = one;
            }
        }
        Ok(())
    }

    fn read_owed_checks(&self, repo: &Repo, batch: &mut PrBatch, deadline: &Deadline) {
        for one in &mut batch.prs {
            let Ok(Some(pull)) = &mut one.result else {
                continue;
            };
            let Some(head) = pull.head_commit_mut() else {
                continue;
            };
            if let Err(why) = self.owed_checks(repo, one.key, head, deadline) {
                one.result = Err(why);
            }
        }
    }

    fn owed_checks(
        &self,
        repo: &Repo,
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
            let out = self.graphql_within(repo, &query, extra, deadline.next_call()?)?;
            ChecksPage::add(number, head, &out)?;
            pages += 1;
        }
        Ok(())
    }

    fn main_runs_from(
        &self,
        repo: &Repo,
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
            let out = self.graphql_within(repo, &query, extra, deadline.next_call()?)?;
            let page = MainRunsAnswer::page(&out).map_err(|why| Self::garbled(repo, why))?;
            runs.add(page);
        }
        Err(ChecksPage::too_many("main"))
    }

    fn commit_runs(&self, repo: &Repo, commit: &str) -> Result<RunList, Error> {
        let path = format!(
            "repos/{}/commits/{commit}/check-runs?per_page=100",
            repo.repo
        );
        let pages = self
            .api
            .page_bodies(&repo.host, &path, LIMIT, ChecksPage::MOST)
            .map_err(Error::from_failed)?;
        if pages.unread.is_some() {
            return Err(ChecksPage::too_many(commit));
        }
        RunList::read(&pages.bodies).map_err(|why| Error::Garbled {
            what: "GitHub's checks".into(),
            why,
        })
    }

    fn listed(&self, repo: &Repo, list: &PrList) -> Result<Vec<Value>, Error> {
        let out = self.graphql_within(repo, &list.query(), list.variables(), LIMIT)?;
        let nodes = PrList::nodes(&out).map_err(|why| Error::Json {
            step: "the PR list is not read",
            why,
        })?;
        Ok(nodes)
    }

    fn listed_own(&self, repo: &Repo, list: &PrList) -> Result<Vec<Value>, Error> {
        Ok(self
            .listed(repo, list)?
            .into_iter()
            .filter(|one| one["isCrossRepository"] != true)
            .collect())
    }

    fn asked(&self, host: &str, path: &str) -> Result<String, Unread> {
        self.api.read(host, path, LIMIT).map_err(|failed| Unread {
            reach: failed.reach(),
            why: AccountAnswer::brief(&WriteAnswer::said(&failed)),
        })
    }

    fn repository(&self, repo: &Repo, query: &str, extra: &[(&str, &str)]) -> Result<Value, Error> {
        self.repository_within(repo, query, extra, LIMIT)
    }

    fn repository_within(
        &self,
        repo: &Repo,
        query: &str,
        extra: &[(&str, &str)],
        limit: Duration,
    ) -> Result<Value, Error> {
        let more = extra
            .iter()
            .map(|(name, value)| ((*name).to_string(), (*value).into()))
            .collect();
        let out = self.graphql_within(repo, query, more, limit)?;
        let page: Value = serde_json::from_str(&out).map_err(|why| Self::garbled(repo, why))?;
        Ok(page["data"]["repository"].clone())
    }

    fn pr_fields(&self, repo: &Repo, number: PrNumber, fields: &str) -> Result<Value, Error> {
        let query = format!(
            "query($owner: String!, $name: String!) {{ repository(owner: $owner, name: $name) {{ \
             again: pullRequest(number: {number}) {{ {fields} }} }} }}"
        );
        let out = self.graphql_within(repo, &query, Map::new(), LIMIT)?;
        let mut answer: Value = serde_json::from_str(&out).map_err(|why| Error::Json {
            step: "no JSON",
            why,
        })?;
        Ok(answer["data"]["repository"]["again"].take())
    }
}

impl Default for GithubApi {
    fn default() -> Self {
        Self::new()
    }
}

impl GitHost for GithubApi {
    fn commits(&self, repo: &Repo, number: PrNumber) -> Result<Vec<CommitAuthor>, Error> {
        self.pr(repo, number).commits()
    }

    fn facts(&self, repo: &Repo, number: PrNumber) -> Result<Facts, Error> {
        self.pr(repo, number).facts()
    }

    fn standing(&self, repo: &Repo, number: PrNumber, id: &str) -> Result<Standing, Error> {
        self.pr(repo, number).standing(id)
    }

    fn review_off(&self, repo: &Repo, number: PrNumber, id: &str) -> bool {
        self.pr(repo, number).review_off(id)
    }

    fn compare(
        &self,
        repo: &Repo,
        number: PrNumber,
        from: &CommitSha,
        to: &CommitSha,
    ) -> Result<String, Error> {
        self.pr(repo, number).compare(from, to)
    }

    fn state(&self, repo: &Repo, number: PrNumber) -> PrState {
        self.pr(repo, number).state()
    }

    fn threads(&self, repo: &Repo, number: PrNumber) -> Result<Vec<Thread>, Error> {
        self.pr(repo, number).threads()
    }

    fn diff(&self, repo: &Repo, number: PrNumber) -> Result<String, Error> {
        self.pr(repo, number).diff()
    }

    fn files(&self, repo: &Repo, number: PrNumber) -> Result<Vec<String>, Error> {
        self.pr(repo, number).files()
    }

    fn thread_starter(&self, repo: &Repo, thread: &str) -> Result<Option<GitLogin>, Error> {
        let out = self.ask(&repo.host, STARTER, &json!({"id": thread}), LIMIT)?;
        let data: Value = serde_json::from_str(&out).map_err(|why| Error::Garbled {
            what: "GitHub's thread".into(),
            why,
        })?;
        Ok(
            data["data"]["node"]["comments"]["nodes"][0]["author"]["login"]
                .as_str()
                .and_then(|raw| raw.parse().ok()),
        )
    }

    fn comment_author(&self, repo: &Repo, id: &str) -> Result<Option<GitLogin>, Error> {
        let path = format!("repos/{}/pulls/comments/{id}", repo.repo);
        let out = self.read(repo, &path)?;
        let data: Value = serde_json::from_str(&out).map_err(|why| Error::Garbled {
            what: "GitHub's comment".into(),
            why,
        })?;
        Ok(data["user"]["login"]
            .as_str()
            .and_then(|raw| raw.parse().ok()))
    }

    fn job_log(&self, repo: &Repo, id: &str) -> Result<String, Error> {
        let path = format!("repos/{}/actions/jobs/{id}/logs", repo.repo);
        self.read(repo, &path)
    }

    fn failed_runs(&self, repo: &Repo, head: &CommitSha) -> Result<Vec<String>, Error> {
        let path = format!(
            "repos/{}/actions/runs?head_sha={head}&status=completed&per_page=100",
            repo.repo
        );
        let out = self.read(repo, &path)?;
        RunList::failed_run_ids(&out).map_err(|why| Self::garbled(repo, why))
    }

    fn merged_reviews(&self, repo: &Repo, since: &str) -> Result<Vec<MergedReview>, Error> {
        let filter = format!("repo:{} is:pr is:merged merged:>={since}", repo.repo);
        let out = self.ask(&repo.host, reviews::MERGED, &json!({"q": filter}), LIMIT)?;
        let found: Value = serde_json::from_str(&out).map_err(|why| Self::garbled(repo, why))?;
        let login = |node: &Value| {
            node["author"]["login"]
                .as_str()
                .and_then(|raw| raw.parse::<GitLogin>().ok())
        };
        Ok(found["data"]["search"]["nodes"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|pr| MergedReview {
                author: login(pr),
                reviewers: pr["reviews"]["nodes"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(login)
                    .collect(),
            })
            .collect())
    }

    fn failed_checks(&self, repo: &Repo, commit: &str) -> Result<u64, Error> {
        Ok(self.commit_runs(repo, commit)?.failed())
    }

    fn my_teams(&self, repo: &Repo) -> Result<Vec<String>, Error> {
        let items = self
            .api
            .pages(&repo.host, "user/teams?per_page=100", LIMIT)
            .map_err(Error::from_failed)?;
        Ok(items
            .iter()
            .filter_map(|one| one["slug"].as_str().map(String::from))
            .collect())
    }

    fn open_numbers(&self, repo: &Repo, limit: Duration) -> Result<Vec<PrNumber>, Error> {
        self.open_numbers_from(repo, None, &Deadline::start(limit))
    }

    fn repo_document(
        &self,
        repo: &Repo,
        numbers: &[PrNumber],
        ticket_keys: &[TicketKey],
        limit: Duration,
    ) -> Result<RepoDocument, Error> {
        let deadline = Deadline::start(limit);
        let query = PrQuery::document(numbers, ticket_keys);
        let variables = PrQuery::document_variables(ticket_keys);
        let out = self.graphql_within(repo, &query, variables, limit)?;
        let read = PrAnswer::read(&out).map_err(|why| Self::garbled(repo, why))?;
        let long = read.long_threads(numbers);
        let DocumentRead {
            mut doc,
            next,
            runs,
        } = read
            .document(numbers, ticket_keys.len(), names)
            .map_err(|why| Self::garbled(repo, why))?;
        self.read_long_threads(repo, &long, &mut doc.batch, &deadline)?;
        self.read_owed_checks(repo, &mut doc.batch, &deadline);
        doc.main_runs =
            MainRuns(runs.and_then(|first| self.main_runs_from(repo, first, &deadline)));
        if let Some(cursor) = next {
            doc.open
                .extend(self.open_numbers_from(repo, Some(cursor), &deadline)?);
        }
        Ok(doc)
    }

    fn repo_probe(
        &self,
        repo: &Repo,
        numbers: &[PrNumber],
        merged: &[PrNumber],
        limit: Duration,
    ) -> Result<RepoProbe, Error> {
        let deadline = Deadline::start(limit);
        let query = PrQuery::probe(numbers, merged);
        let out = self.graphql_within(repo, &query, Map::new(), limit)?;
        let ProbeRead { mut probe, next } = PrAnswer::read(&out)
            .map_err(|why| Self::garbled(repo, why))?
            .probe(numbers, merged)
            .map_err(|why| Self::garbled(repo, why))?;
        if let Some(cursor) = next {
            probe
                .open
                .extend(self.open_numbers_from(repo, Some(cursor), &deadline)?);
        }
        Ok(probe)
    }

    fn prs(&self, repo: &Repo, numbers: &[PrNumber], limit: Duration) -> Result<PrBatch, Error> {
        let deadline = Deadline::start(limit);
        let mut all = PrBatch::default();
        for chunk in numbers.chunks(PrBatch::SIZE) {
            let query = PrQuery::of(chunk).text();
            let out = self.graphql_within(repo, &query, Map::new(), deadline.next_call()?)?;
            let read = PrAnswer::read(&out).map_err(|why| Self::garbled(repo, why))?;
            let long = read.long_threads(chunk);
            let mut batch = read.batch(chunk);
            self.read_long_threads(repo, &long, &mut batch, &deadline)?;
            self.read_owed_checks(repo, &mut batch, &deadline);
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

    fn branch_tips(
        &self,
        repo: &Repo,
        names: &[String],
        limit: Duration,
    ) -> Result<Vec<Keyed<String, CommitSha>>, Error> {
        let (query, fields) = (TipAnswer::query(names), TipAnswer::variables(names));
        let out = self.graphql_within(repo, &query, fields, limit)?;
        TipAnswer::read(&out, names).map_err(|why| Self::garbled(repo, why))
    }

    fn behind(
        &self,
        repo: &Repo,
        tip: &str,
        head: &str,
        limit: Duration,
    ) -> Result<Compared, Error> {
        let path = format!("repos/{}/compare/{tip}...{head}?per_page=1", repo.repo);
        let out = self
            .within(&repo.host, &path, limit)
            .map_err(Error::from_failed)?;
        CompareAnswer::read(&out).map_err(|why| Self::garbled(repo, why))
    }

    fn talk(&self, repo: &Repo, number: PrNumber) -> Result<Talk, Error> {
        let node = self.pr_fields(repo, number, &PrQuery::talk_fields())?;
        Talk::read(&node).map_err(|why| Error::Json {
            step: "the PR's comments are not read",
            why,
        })
    }

    fn reviews(&self, repo: &Repo, number: PrNumber) -> Result<Vec<HostReview>, Error> {
        self.pr(repo, number).reviews()
    }

    fn conversation(&self, repo: &Repo, number: PrNumber) -> Result<Vec<HostComment>, Error> {
        self.pr(repo, number).conversation()
    }

    fn line_comments(&self, repo: &Repo, number: PrNumber) -> Result<Vec<LineComment>, Error> {
        self.pr(repo, number).line_comments()
    }

    fn posted(&self, repo: &Repo, number: PrNumber) -> Result<Posted, Error> {
        self.pr(repo, number).posted()
    }

    fn summary(&self, repo: &Repo, number: PrNumber) -> Result<Summary, Error> {
        self.pr(repo, number).summary()
    }

    fn detail(&self, repo: &Repo, number: PrNumber) -> Result<Detail, Error> {
        self.pr(repo, number).detail()
    }

    fn thread_talk(&self, repo: &Repo, thread: &str) -> Result<Option<ThreadTalk>, Error> {
        let out = self.ask(&repo.host, LINE, &json!({"thread": thread}), LIMIT)?;
        let answer: Value = serde_json::from_str(&out).map_err(|why| Error::Json {
            step: "no JSON",
            why,
        })?;
        Ok(ThreadTalkAnswer::read(&answer["data"]["node"]))
    }

    fn check_runs(&self, repo: &Repo, commit: &str) -> Result<Vec<CheckRun>, Error> {
        Ok(self.commit_runs(repo, commit)?.runs())
    }

    fn open_prs(&self, repo: &Repo) -> Result<Vec<OpenPr>, Error> {
        let list = PrList {
            states: "OPEN",
            head: None,
            first: 100,
        };
        Ok(OpenList::read(&self.listed(repo, &list)?))
    }

    fn search_prs(
        &self,
        repo: &Repo,
        state: &str,
        search: Option<String>,
    ) -> Result<Vec<OpenPr>, Error> {
        if let Some(q) = search.as_deref() {
            let qualifier = match state {
                "open" => " is:open",
                "merged" => " is:merged",
                _ => "",
            };
            let query = format!("repo:{} is:pr{qualifier} {q}", repo.repo);
            let out = self.ask(&repo.host, prlist::SEARCH, &json!({"q": query}), LIMIT)?;
            let nodes = PrList::found(&out).map_err(|why| Error::Json {
                step: "the PR search is not read",
                why,
            })?;
            return Ok(OpenList::read(&nodes));
        }
        let states = match state {
            "merged" => "MERGED",
            "all" => "OPEN, CLOSED, MERGED",
            _ => "OPEN",
        };
        let list = PrList {
            states,
            head: None,
            first: 100,
        };
        Ok(OpenList::read(&self.listed(repo, &list)?))
    }

    fn workflow_runs(&self, repo: &Repo, filter: &RunFilter) -> Result<Vec<WorkflowRun>, Error> {
        let mut path = format!("repos/{}/actions/runs?per_page=50", repo.repo);
        if let Some(branch) = &filter.branch {
            path.push_str("&branch=");
            path.push_str(&encode(branch, false));
        }
        if let Some(head) = &filter.head {
            path.push_str("&head_sha=");
            path.push_str(&encode(head, false));
        }
        let out = self.read(repo, &path)?;
        let data: Value = serde_json::from_str(&out).map_err(|why| Error::Garbled {
            what: "GitHub's workflow runs".into(),
            why,
        })?;
        let needle = filter.workflow.as_deref().map(str::to_ascii_lowercase);
        Ok(data["workflow_runs"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|one| {
                needle.as_ref().is_none_or(|wanted| {
                    let name = one["name"].as_str().unwrap_or_default();
                    let wf_path = one["path"].as_str().unwrap_or_default();
                    name.to_ascii_lowercase().contains(wanted)
                        || wf_path.to_ascii_lowercase().contains(wanted)
                })
            })
            .filter_map(|one| {
                let id = one["id"].as_u64()?.to_string();
                Some(WorkflowRun {
                    id,
                    name: one["name"].as_str().unwrap_or_default().to_string(),
                    status: one["status"].as_str().unwrap_or_default().to_string(),
                    conclusion: one["conclusion"].as_str().unwrap_or_default().to_string(),
                    attempt: u32::try_from(one["run_attempt"].as_u64().unwrap_or(1))
                        .unwrap_or(u32::MAX),
                    head_sha: one["head_sha"].as_str().unwrap_or_default().to_string(),
                    base_sha: one["pull_requests"][0]["base"]["sha"]
                        .as_str()
                        .unwrap_or_default()
                        .to_string(),
                    event: one["event"].as_str().unwrap_or_default().to_string(),
                })
            })
            .collect())
    }

    fn run_jobs(&self, repo: &Repo, run: &str, attempt: Option<u32>) -> Result<Vec<RunJob>, Error> {
        let path = match attempt {
            Some(attempt) => format!(
                "repos/{}/actions/runs/{run}/attempts/{attempt}/jobs?per_page=100",
                repo.repo
            ),
            None => format!("repos/{}/actions/runs/{run}/jobs?per_page=100", repo.repo),
        };
        let out = self.read(repo, &path)?;
        let data: Value = serde_json::from_str(&out).map_err(|why| Error::Garbled {
            what: "GitHub's run jobs".into(),
            why,
        })?;
        Ok(data["jobs"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|one| {
                let id = one["id"].as_u64()?.to_string();
                Some(RunJob {
                    id,
                    name: one["name"].as_str().unwrap_or_default().to_string(),
                    status: one["status"].as_str().unwrap_or_default().to_string(),
                    conclusion: one["conclusion"].as_str().unwrap_or_default().to_string(),
                    attempt: u32::try_from(one["run_attempt"].as_u64().unwrap_or(1))
                        .unwrap_or(u32::MAX),
                })
            })
            .collect())
    }

    fn repo_comments(&self, repo: &Repo, page: u32) -> Result<Vec<LineComment>, Error> {
        let path = format!(
            "repos/{}/pulls/comments?per_page=100&sort=created&direction=desc&page={page}",
            repo.repo
        );
        let out = self.read(repo, &path)?;
        LineList::read(&out).map_err(|why| Error::Garbled {
            what: "GitHub's comments".into(),
            why,
        })
    }

    fn visible(&self, host: &str) -> Result<Vec<VisibleRepo>, Error> {
        let items = self
            .api
            .pages(
                host,
                "user/repos?per_page=100&sort=pushed&affiliation=owner,collaborator,organization_member",
                LIMIT,
            )
            .map_err(|failed| AccountAnswer::brief_error(Error::from_failed(failed)))?;
        Ok(VisibleList::read(&items))
    }

    fn my_ended(&self, host: &str, since: Option<String>) -> Result<Vec<EndedPr>, Error> {
        let query = match since {
            Some(since) => format!("{ENDED} closed:>={since}"),
            None => ENDED.to_string(),
        };
        let mut found = Vec::new();
        let mut after = String::new();
        for _ in 0..SEARCH_PAGES {
            let mut variables = json!({"q": query});
            if !after.is_empty() {
                variables["after"] = after.clone().into();
            }
            let out = self
                .ask(host, SEARCH, &variables, LIMIT)
                .map_err(AccountAnswer::brief_error)?;
            let page = EndedPage::read(&out).map_err(|why| Error::Garbled {
                what: format!("GitHub's search answer on {host} is no JSON"),
                why,
            })?;
            found.extend(page.prs);
            let Some(next) = page.next else {
                break;
            };
            after = next;
        }
        Ok(found)
    }

    fn note(&self, repo: &Repo, number: PrNumber, body: &str) -> Wrote {
        self.pr(repo, number).note(body)
    }

    fn comment(&self, repo: &Repo, number: PrNumber, body: &str) -> Wrote {
        self.pr(repo, number).comment(body)
    }

    fn comment_once(&self, repo: &Repo, number: PrNumber, body: &str) -> Wrote {
        self.pr(repo, number).comment_once(body)
    }

    fn reply(&self, repo: &Repo, number: PrNumber, thread: &str, body: &str) -> Wrote {
        self.pr(repo, number).reply(thread, body)
    }

    fn edit(&self, repo: &Repo, number: PrNumber, edit: &Edit) -> Wrote {
        self.pr(repo, number).edit(edit)
    }

    fn set_base(&self, repo: &Repo, number: PrNumber, base: &str) -> Wrote {
        self.pr(repo, number).set_base(base)
    }

    fn approve(&self, repo: &Repo, number: PrNumber, head: &CommitSha) -> Wrote {
        self.pr(repo, number).approve(head)
    }

    fn review(
        &self,
        repo: &Repo,
        number: PrNumber,
        event: ReviewEvent,
        head: &CommitSha,
        body: &str,
        inline: &[Inline],
    ) -> Wrote {
        self.pr(repo, number).review(event, head, body, inline)
    }

    fn edit_review(&self, repo: &Repo, number: PrNumber, id: &str, body: &str) -> Wrote {
        self.pr(repo, number).edit_review(id, body)
    }

    fn dismiss(&self, repo: &Repo, number: PrNumber, id: &str, message: &str) -> Wrote {
        self.pr(repo, number).dismiss(id, message)
    }

    fn hide_review(&self, repo: &Repo, number: PrNumber, id: &str) -> Wrote {
        self.pr(repo, number).hide_review(id)
    }

    fn fold_notes_after_merge(&self, repo: &Repo, number: PrNumber) -> Result<(), Error> {
        self.pr(repo, number).fold_notes_after_merge()
    }

    fn fold_old_reviews(&self, repo: &Repo, number: PrNumber, lock: &str) -> Result<(), Error> {
        self.pr(repo, number).fold_old_reviews(lock)
    }

    fn ready(&self, repo: &Repo, number: PrNumber) -> Wrote {
        self.pr(repo, number).ready()
    }

    fn merge(&self, repo: &Repo, number: PrNumber, method: MergeMethod, head: &CommitSha) -> Wrote {
        self.pr(repo, number).merge(method, head)
    }

    fn request_reviewers(&self, repo: &Repo, number: PrNumber, logins: &[GitLogin]) -> Wrote {
        self.pr(repo, number).request_reviewers(logins)
    }

    fn remove_reviewers(&self, repo: &Repo, number: PrNumber, logins: &[GitLogin]) -> Wrote {
        self.pr(repo, number).remove_reviewers(logins)
    }

    fn minimize(&self, repo: &Repo, node: &str) -> Wrote {
        self.write_graphql(repo, MINIMIZE, &json!({"id": node}))
    }

    fn delete_comment(&self, repo: &Repo, id: &str) -> Wrote {
        let path = format!("repos/{}/issues/comments/{id}", repo.repo);
        match self.write_rest(repo, "DELETE", &path, None) {
            Wrote::Refused(why) if matches!(Error::from_line(why.0.clone()), Error::Gone(_)) => {
                Wrote::Already
            }
            other => other,
        }
    }

    fn edit_comment(&self, repo: &Repo, id: &str, body: &str) -> Wrote {
        let path = format!("repos/{}/issues/comments/{id}", repo.repo);
        let payload = json!({"body": prw_types::footer::Footer::Short.add(body)});
        self.write_rest(repo, "PATCH", &path, Some(payload))
    }

    fn edit_inline(&self, repo: &Repo, id: &str, body: &str) -> Wrote {
        let path = format!("repos/{}/pulls/comments/{id}", repo.repo);
        let payload = json!({"body": prw_types::footer::Footer::Inline.add(body)});
        self.write_rest(repo, "PATCH", &path, Some(payload))
    }

    fn resolve(&self, repo: &Repo, thread: &str) -> Wrote {
        self.write_graphql(repo, RESOLVE, &json!({"id": thread}))
    }

    fn rerun_failed(&self, repo: &Repo, run: &str) -> Wrote {
        let path = format!("repos/{}/actions/runs/{run}/rerun-failed-jobs", repo.repo);
        self.write_rest(repo, "POST", &path, None)
    }

    fn branches_named(&self, repo: &Repo, key: &TicketKey) -> Result<Vec<String>, Error> {
        let found = self.repository(repo, NAMED, &[("key", key.as_str())])?;
        Ok(names(&found["refs"]))
    }

    fn branches(&self, repo: &Repo, keys: &[TicketKey]) -> Result<Vec<String>, Error> {
        self.branches_within(repo, keys, LIMIT)
    }

    fn branches_within(
        &self,
        repo: &Repo,
        keys: &[TicketKey],
        limit: Duration,
    ) -> Result<Vec<String>, Error> {
        if keys.is_empty() {
            return Ok(Vec::new());
        }
        let declared: Vec<String> = (0..keys.len())
            .map(|n| format!(", $k{n}: String!"))
            .collect();
        let asked: Vec<String> = (0..keys.len())
            .map(|n| {
                format!(
                    "k{n}: refs(refPrefix: \"refs/heads/\", query: $k{n}, first: 100) {{ nodes {{ name }} }}"
                )
            })
            .collect();
        let query = format!(
            "query($owner: String!, $name: String!{}) {{ repository(owner: $owner, name: $name) {{ {} }} }}",
            declared.concat(),
            asked.join(" ")
        );
        let values: Vec<(String, &str)> = keys
            .iter()
            .enumerate()
            .map(|(n, key)| (format!("k{n}"), key.as_str()))
            .collect();
        let extra: Vec<(&str, &str)> = values
            .iter()
            .map(|(name, key)| (name.as_str(), *key))
            .collect();
        let found = self.repository_within(repo, &query, &extra, limit)?;
        let mut all: Vec<String> = (0..keys.len())
            .flat_map(|n| names(&found[format!("k{n}")]))
            .collect();
        all.sort();
        all.dedup();
        Ok(all)
    }

    fn open_prs_on(&self, repo: &Repo, branch: &str) -> Result<Vec<String>, Error> {
        let owner = repo.repo.owner();
        let quoted = encode(branch, false);
        let mut found = Vec::new();
        for side in [format!("base={quoted}"), format!("head={owner}:{quoted}")] {
            let path = format!("repos/{}/pulls?state=open&{side}&per_page=10", repo.repo);
            let out = self.read(repo, &path)?;
            let listed: Vec<Value> = serde_json::from_str(&out).map_err(|why| Error::Garbled {
                what: "GitHub's open PRs".into(),
                why,
            })?;
            found.extend(
                listed
                    .iter()
                    .filter_map(|one| one["number"].as_u64().map(|n| n.to_string())),
            );
        }
        found.sort();
        found.dedup();
        Ok(found)
    }

    fn open_pr_on(&self, repo: &Repo, branch: &str) -> Result<Option<String>, Error> {
        let list = PrList {
            states: "OPEN",
            head: Some(branch),
            first: 1,
        };
        let found = self.listed(repo, &list)?;
        Ok(found
            .first()
            .and_then(|one| one["url"].as_str())
            .filter(|url| !url.is_empty())
            .map(String::from))
    }

    fn base_merged(&self, repo: &Repo, branch: &str) -> Result<bool, Error> {
        let list = PrList {
            states: "OPEN, CLOSED, MERGED",
            head: Some(branch),
            first: 10,
        };
        let all = self.listed(repo, &list)?;
        let newest = all.iter().max_by_key(|one| one["number"].as_u64());
        Ok(newest.is_some_and(|one| one["state"] == "MERGED")
            && !all.iter().any(|one| one["state"] == "OPEN"))
    }

    fn delete_branch(&self, repo: &Repo, branch: &str) -> Wrote {
        let path = format!(
            "repos/{}/git/refs/heads/{}",
            repo.repo,
            encode(branch, true)
        );
        match self.write_rest(repo, "DELETE", &path, None) {
            Wrote::Refused(why) if why.0.to_lowercase().contains(MISSING) => Wrote::Already,
            other => other,
        }
    }

    fn create_pr(
        &self,
        repo: &Repo,
        branch: &str,
        base: &str,
        title: &str,
        body: &Path,
        draft: bool,
    ) -> Wrote {
        let text = match std::fs::read_to_string(body) {
            Ok(text) => text,
            Err(why) => {
                return Wrote::Refused(prw_core::githost::Why(format!(
                    "cannot read {}: {why}",
                    body.display()
                )))
            }
        };
        let path = format!("repos/{}/pulls", repo.repo);
        let payload = json!({
            "title": title,
            "head": branch,
            "base": base,
            "body": text,
            "draft": draft,
        });
        match self.write_rest(repo, "POST", &path, Some(payload)) {
            Wrote::Done(out) => {
                let url = serde_json::from_str::<Value>(&out)
                    .ok()
                    .and_then(|created| created["html_url"].as_str().map(String::from))
                    .unwrap_or_default();
                Wrote::Done(url)
            }
            other => other,
        }
    }

    fn merged_under(
        &self,
        repo: &Repo,
        branch: &str,
        default: &str,
    ) -> Result<Option<(PrNumber, CommitSha)>, Error> {
        let list = PrList {
            states: "OPEN, CLOSED, MERGED",
            head: Some(branch),
            first: 10,
        };
        let own = self.listed_own(repo, &list)?;
        let own: Vec<&Value> = own.iter().collect();
        if own.iter().any(|one| one["state"] == "OPEN") {
            return Ok(None);
        }
        let Some(newest) = own.iter().max_by_key(|one| one["number"].as_u64()) else {
            return Ok(None);
        };
        let by_you = newest["state"] == "MERGED"
            && newest["baseRefName"] == default
            && repo.me.as_ref().is_some_and(|me| {
                newest["author"]["login"]
                    .as_str()
                    .is_some_and(|by| me.is(by))
            });
        Ok(by_you
            .then(|| {
                Some((
                    PrNumber::new(newest["number"].as_u64().unwrap_or(0)),
                    newest["headRefOid"].as_str()?.parse().ok()?,
                ))
            })
            .flatten())
    }

    fn merged_into(&self, repo: &Repo, default: &str) -> Result<Vec<(PrNumber, CommitSha)>, Error> {
        let Some(me) = repo.me.as_ref() else {
            return Ok(Vec::new());
        };
        let search = format!(
            "repo:{} is:pr is:merged author:{me} base:{default}",
            repo.repo
        );
        let out = self.ask(&repo.host, MINE, &json!({"q": search}), LIMIT)?;
        let listed: Vec<Value> = PrList::found(&out)
            .map_err(|why| Error::Json {
                step: "the PR list is not read",
                why,
            })?
            .into_iter()
            .filter(|one| one["isCrossRepository"] != true)
            .collect();
        Ok(listed
            .iter()
            .filter_map(|one| {
                Some((
                    PrNumber::new(one["number"].as_u64().unwrap_or(0)),
                    one["headRefOid"].as_str()?.parse().ok()?,
                ))
            })
            .collect())
    }

    fn code_holds(&self, repo: &Repo, name: &str) -> Result<bool, Error> {
        let query = encode(&format!("{name} repo:{}", repo.repo), false);
        let path = format!("search/code?q={query}&per_page=1");
        let out = self.read(repo, &path)?;
        let found: Value = serde_json::from_str(&out).map_err(|why| Self::garbled(repo, why))?;
        Ok(found["total_count"].as_u64().is_some_and(|n| n > 0))
    }

    fn clone_repo(&self, repo: &Repo, target: &str) -> Result<(), Failed> {
        let url = format!("https://{}/{}.git", repo.host_or_default(), repo.repo);
        crate::gitcli::GitCli::clone_https(&url, target, CLONE)
    }

    fn file_since(
        &self,
        host: &str,
        repo: &RepoSlug,
        path: &str,
        etag: Option<String>,
    ) -> Result<(Option<String>, String), Error> {
        let address = format!("repos/{repo}/contents/{path}");
        let mut headers = vec![("Accept", "application/vnd.github.raw")];
        if let Some(etag) = etag.as_deref() {
            headers.push(("If-None-Match", etag));
        }
        let answer = self
            .api
            .read_with(host, &address, &headers, LIMIT)
            .map_err(Error::from_failed)?;
        Ok((answer.etag(), answer.body))
    }

    fn login(&self, host: &str) -> Result<GitLogin, Unread> {
        let out = self.asked(host, "user")?;
        let body: Value = serde_json::from_str(&out).unwrap_or(Value::Null);
        let trimmed = body["login"].as_str().unwrap_or_default().trim();
        if trimmed.is_empty() {
            return Err(Unread {
                why: "GitHub did not say who the token is".into(),
                reach: Reach::Answered,
            });
        }
        trimmed.parse().map_err(|why: BadGitLogin| Unread {
            why: why.to_string(),
            reach: Reach::Answered,
        })
    }

    fn unreadable(&self, host: &str, repo: &RepoSlug) -> Option<Unread> {
        self.asked(host, &format!("repos/{repo}")).err()
    }

    fn quick_login(&self, host: &str) -> Result<Option<GitLogin>, Failed> {
        let answer = self.api.get(host, "user", LOOK)?;
        if answer.status == 401 {
            return Ok(None);
        }
        let body: Value = serde_json::from_str(&answer.ok()?.body).map_err(|why| {
            Failed::Said(format!("GitHub's answer for the user is no JSON: {why}"))
        })?;
        body["login"]
            .as_str()
            .filter(|login| !login.is_empty())
            .map(|login| {
                login
                    .parse()
                    .map_err(|why: BadGitLogin| Failed::Said(why.to_string()))
            })
            .transpose()
    }

    fn quick_repo(&self, host: &str, repo: &RepoSlug) -> Result<(), Failed> {
        self.look(host, &format!("repos/{repo}")).map(drop)
    }

    fn signed_in(&self, host: &str) -> bool {
        matches!(self.quick_login(host), Ok(Some(_)))
    }

    fn unreachable(&self, host: &str) -> bool {
        self.api
            .get(host, "rate_limit", LOOK)
            .is_err_and(|failed| failed.is_network())
    }

    fn sign_in(&self, host: &str, token: &str) -> Result<GitLogin, SignInRefused> {
        let unsaved = |failed: Failed| {
            let why = WriteAnswer::said(&failed);
            if failed.is_network() {
                SignInRefused::Unreached(why)
            } else {
                SignInRefused::Unsaved(why)
            }
        };
        let answer = self
            .api
            .fetch(host, Some(token), &Call::get("user", LOOK))
            .map_err(unsaved)?;
        if answer.status == 401 {
            return Err(SignInRefused::Refused);
        }
        let scopes = answer.scopes();
        let answer = answer.ok().map_err(unsaved)?;
        if let Some(missing) = scopes
            .map(|held| scopes_lacking(&held))
            .filter(|lack| !lack.is_empty())
        {
            return Err(SignInRefused::Lacks(missing));
        }
        let login: GitLogin = serde_json::from_str::<Value>(&answer.body)
            .ok()
            .and_then(|body| body["login"].as_str()?.parse().ok())
            .ok_or_else(|| SignInRefused::Unsaved("GitHub did not say who the token is".into()))?;
        Keychain::for_optional(self.api.state_dir())
            .put_github(host, token)
            .map_err(unsaved)?;
        let cache_host = if host.is_empty() { "github.com" } else { host };
        prw_core::login::LoginCache::put(cache_host, login.clone(), prw_types::clock::now());
        Ok(login)
    }

    fn credential(&self, host: &str) -> Option<String> {
        Keychain::for_optional(self.api.state_dir())
            .get_github(host)
            .ok()
            .flatten()
    }

    fn token_place(&self, host: &str) -> TokenPlace {
        Keychain::for_optional(self.api.state_dir()).github_place(host)
    }

    fn token_page(&self, host: &str, note: &str) -> String {
        let host = if host.is_empty() { "github.com" } else { host };
        format!(
            "https://{host}/settings/tokens/new?scopes={}&description={}",
            SCOPES.join(","),
            encode(note, false)
        )
    }
}

impl ReleaseFeed for GithubApi {
    fn list(&self, host: &str, repo: &RepoSlug) -> Result<String, Error> {
        self.read_on(host, &ReleaseList::path(repo))
    }

    fn latest(&self, host: &str, repo: &RepoSlug) -> Result<String, Error> {
        self.read_on(host, &format!("repos/{repo}/releases/latest"))
    }

    fn list_since(
        &self,
        host: &str,
        repo: &RepoSlug,
        etag: Option<String>,
    ) -> Result<(Option<String>, String), Error> {
        let path = ReleaseList::path(repo);
        let mut headers = Vec::new();
        if let Some(etag) = etag.as_deref() {
            headers.push(("If-None-Match", etag));
        }
        let answer = self
            .api
            .read_with(host, &path, &headers, LIMIT)
            .map_err(Error::from_failed)?;
        Ok((answer.etag(), answer.body))
    }

    fn download(
        &self,
        host: &str,
        repo: &RepoSlug,
        tag: &str,
        name: &str,
        folder: &Path,
    ) -> Result<(), Error> {
        let out = self.read_on(host, &format!("repos/{repo}/releases/tags/{tag}"))?;
        let release: Value = serde_json::from_str(&out).map_err(|why| Error::Garbled {
            what: format!("GitHub's release {tag} is no JSON"),
            why,
        })?;
        let url = release["assets"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|asset| asset["name"].as_str() == Some(name))
            .and_then(|asset| asset["url"].as_str())
            .map(str::trim)
            .filter(|url| !url.is_empty())
            .ok_or_else(|| Error::Said(format!("release {tag} has no asset {name}")))?;
        let bytes = self
            .api
            .read_bytes(
                host,
                url,
                &[("Accept", "application/octet-stream")],
                DOWNLOAD,
            )
            .map_err(Error::from_failed)?;
        std::fs::create_dir_all(folder)
            .map_err(|why| Error::Said(format!("cannot create {}: {why}", folder.display())))?;
        let target = folder.join(name);
        std::fs::write(&target, bytes)
            .map_err(|why| Error::Said(format!("cannot write {}: {why}", target.display())))
    }
}

const NAMED: &str = "query($owner: String!, $name: String!, $key: String!) { repository(owner: $owner, name: $name) \
    { refs(refPrefix: \"refs/heads/\", query: $key, first: 100) { nodes { name } } } }";
const SEARCH: &str = "query($q: String!, $after: String) { search(query: $q, type: ISSUE, first: 100, after: $after) \
    { pageInfo { hasNextPage endCursor } nodes { ... on PullRequest { number title url closedAt mergedAt headRefName body \
    repository { nameWithOwner } } } } }";
const SEARCH_PAGES: usize = 10;
const ENDED: &str = "is:pr author:@me is:closed";

const MISSING: &str = "reference does not exist";

const SCOPES: [&str; 3] = ["repo", "read:org", "workflow"];

fn scopes_lacking(held: &[String]) -> Vec<String> {
    let has = |scope: &str| held.iter().any(|one| one == scope);
    let org = has("read:org") || has("write:org") || has("admin:org");
    SCOPES
        .iter()
        .filter(|scope| match **scope {
            "read:org" => !org,
            other => !has(other),
        })
        .map(ToString::to_string)
        .collect()
}

fn encode(text: &str, slashes: bool) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                char::from(byte).to_string()
            }
            b'/' if slashes => "/".into(),
            other => format!("%{other:02X}"),
        })
        .collect()
}

fn names(refs: &Value) -> Vec<String> {
    refs["nodes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|node| node["name"].as_str().map(String::from))
        .collect()
}

const DOWNLOAD: Duration = Duration::from_mins(15);

const CLONE: Duration = Duration::from_secs(600);
