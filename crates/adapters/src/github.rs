use std::path::Path;
use std::time::Duration;

use serde_json::{json, Map, Value};

use prw_core::githost::remotepr::Talk;
use prw_core::githost::{
    CheckRun, CommitAuthor, Compared, Detail, Edit, EndedPr, Facts, GitHost, HostComment,
    HostReview, Inline, Keyed, LineComment, MergeMethod, MergedReview, OpenPr, Posted, PrBatch,
    PrState, RepoDocument, RepoProbe, ReviewEvent, RunFilter, RunJob, SignInRefused, Standing,
    Summary, Thread, ThreadTalk, Unread, VisibleRepo, Why, WorkflowRun, Wrote,
};
use prw_core::process::Failed;
use prw_core::releasefeed::ReleaseFeed;
use prw_core::tokens::TokenPlace;
use prw_core::HostError as Error;
use prw_types::commitsha::CommitSha;
use prw_types::gitlogin::GitLogin;
use prw_types::prkey::PrNumber;
use prw_types::reposlug::RepoSlug;
use prw_types::settings::Repo;
use prw_types::statedir::StateDir;
use prw_types::ticketkey::TicketKey;

mod account;
mod actions;
mod answer;
mod api;
mod asseturl;
pub use api::CONNECT_LIMIT;
mod batch;
mod branches;
mod call;
mod checkspage;
mod commentlist;
mod compareanswer;
mod deadline;
mod endedpage;
mod fields;
mod host;
mod linelist;
mod mainruns;
mod numberedpr;
mod openlist;
mod pagebodies;
mod pause;
mod postedanswer;
mod pr;
mod pranswer;
mod prlist;
mod prquery;
mod redirects;
mod releaselist;
mod releases;
mod reviewlist;
mod reviews;
mod runlist;
mod senderr;
mod state;
mod threads;
mod threadtalkanswer;
mod tipanswer;
mod viewanswer;
mod visiblelist;
mod wrote;

use actions::GithubActions;
use api::Api;
use batch::GithubBatch;
use branches::GithubBranches;
use host::GithubHost;
use linelist::LineList;
use pr::GithubPr;
use prquery::PrQuery;
use releases::GithubReleases;
use threads::{RESOLVE, STARTER};
use threadtalkanswer::ThreadTalkAnswer;
use wrote::WriteAnswer;

pub(super) const LIMIT: Duration = prw_core::githost::CALL_LIMIT;

const REPLY: &str = "mutation($thread: ID!, $body: String!) { addPullRequestReviewThreadReply(input: {pullRequestReviewThreadId: $thread, body: $body}) { comment { url } } }";
const LINE: &str = "query($thread: ID!) { node(id: $thread) { __typename ... on PullRequestReviewThread { isResolved \
    comments(last: 50) { nodes { createdAt publishedAt body author { login } } } } } }";
const MINIMIZE: &str = "mutation($id: ID!) { minimizeComment(input: {subjectId: $id, classifier: OUTDATED}) { minimizedComment { isMinimized } } }";
const CLONE: Duration = Duration::from_secs(600);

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

    fn host<'a>(&'a self, host: &'a str) -> GithubHost<'a> {
        GithubHost { github: self, host }
    }

    fn actions<'a>(&'a self, repo: &'a Repo) -> GithubActions<'a> {
        GithubActions { github: self, repo }
    }

    fn batch<'a>(&'a self, repo: &'a Repo) -> GithubBatch<'a> {
        GithubBatch { github: self, repo }
    }

    fn repo_branches<'a>(&'a self, repo: &'a Repo) -> GithubBranches<'a> {
        GithubBranches { github: self, repo }
    }

    fn releases<'a>(&'a self, host: &'a str, repo: &'a RepoSlug) -> GithubReleases<'a> {
        GithubReleases {
            github: self,
            host,
            repo,
        }
    }

    pub(super) fn read(&self, repo: &Repo, path: &str) -> Result<String, Error> {
        self.read_on(&repo.host, path)
    }

    pub(super) fn read_on(&self, host: &str, path: &str) -> Result<String, Error> {
        self.api.read(host, path, LIMIT).map_err(Error::from_failed)
    }

    pub(super) fn within(&self, host: &str, path: &str, limit: Duration) -> Result<String, Failed> {
        self.api.read(host, path, limit)
    }

    pub(super) fn garbled(repo: &Repo, why: serde_json::Error) -> Error {
        Error::Garbled {
            what: format!("GitHub's answer for {} is no JSON", repo.name),
            why,
        }
    }

    pub(super) fn graphql_within(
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

    pub(super) fn ask(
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

    pub(super) fn check_outward(repo: &Repo, text: &str) -> Result<(), Wrote> {
        if prw_types::outward::Outward::allows_repo(repo.repo.name()) {
            return Ok(());
        }
        prw_types::outward::Outward::check(text).map_err(|why| Wrote::Refused(Why(why.to_string())))
    }

    fn patch_comment(
        &self,
        repo: &Repo,
        path: &str,
        footer: prw_types::footer::Footer,
        body: &str,
    ) -> Wrote {
        if let Err(refused) = Self::check_outward(repo, body) {
            return refused;
        }
        let payload = json!({"body": footer.add(body)});
        self.write_rest(repo, "PATCH", path, Some(payload))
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
        self.actions(repo).job_log(id)
    }

    fn failed_runs(&self, repo: &Repo, head: &CommitSha) -> Result<Vec<String>, Error> {
        self.actions(repo).failed_runs(head)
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
        self.actions(repo).failed_checks(commit)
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

    fn repo_document(
        &self,
        repo: &Repo,
        numbers: &[PrNumber],
        ticket_keys: &[TicketKey],
        limit: Duration,
    ) -> Result<RepoDocument, Error> {
        self.batch(repo).repo_document(numbers, ticket_keys, limit)
    }

    fn repo_probe(
        &self,
        repo: &Repo,
        numbers: &[PrNumber],
        merged: &[PrNumber],
        limit: Duration,
    ) -> Result<RepoProbe, Error> {
        self.batch(repo).repo_probe(numbers, merged, limit)
    }

    fn prs(&self, repo: &Repo, numbers: &[PrNumber], limit: Duration) -> Result<PrBatch, Error> {
        self.batch(repo).prs(numbers, limit)
    }

    fn branch_tips(
        &self,
        repo: &Repo,
        names: &[String],
        limit: Duration,
    ) -> Result<Vec<Keyed<String, CommitSha>>, Error> {
        self.repo_branches(repo).branch_tips(names, limit)
    }

    fn behind(
        &self,
        repo: &Repo,
        tip: &str,
        head: &str,
        limit: Duration,
    ) -> Result<Compared, Error> {
        self.repo_branches(repo).behind(tip, head, limit)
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
        self.actions(repo).check_runs(commit)
    }

    fn open_prs(&self, repo: &Repo) -> Result<Vec<OpenPr>, Error> {
        self.repo_branches(repo).open_prs()
    }

    fn search_prs(
        &self,
        repo: &Repo,
        state: &str,
        search: Option<String>,
    ) -> Result<Vec<OpenPr>, Error> {
        self.repo_branches(repo)
            .search_prs(state, search.as_deref())
    }

    fn workflow_runs(&self, repo: &Repo, filter: &RunFilter) -> Result<Vec<WorkflowRun>, Error> {
        self.actions(repo).workflow_runs(filter)
    }

    fn run_jobs(&self, repo: &Repo, run: &str, attempt: Option<u32>) -> Result<Vec<RunJob>, Error> {
        self.actions(repo).run_jobs(run, attempt)
    }

    fn repo_comments(&self, repo: &Repo, page: u32) -> Result<Vec<LineComment>, Error> {
        let path = format!(
            "repos/{}/pulls/comments?per_page=30&sort=created&direction=desc&page={page}",
            repo.repo
        );
        let out = self.read(repo, &path)?;
        LineList::read(&out).map_err(|why| Error::Garbled {
            what: "GitHub's comments".into(),
            why,
        })
    }

    fn visible(&self, host: &str) -> Result<Vec<VisibleRepo>, Error> {
        self.host(host).visible()
    }

    fn my_ended(&self, host: &str, since: Option<String>) -> Result<Vec<EndedPr>, Error> {
        self.host(host).my_ended(since)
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
        self.patch_comment(repo, &path, prw_types::footer::Footer::Short, body)
    }

    fn edit_inline(&self, repo: &Repo, id: &str, body: &str) -> Wrote {
        let path = format!("repos/{}/pulls/comments/{id}", repo.repo);
        self.patch_comment(repo, &path, prw_types::footer::Footer::Inline, body)
    }

    fn resolve(&self, repo: &Repo, thread: &str) -> Wrote {
        self.write_graphql(repo, RESOLVE, &json!({"id": thread}))
    }

    fn rerun_failed(&self, repo: &Repo, run: &str) -> Wrote {
        self.actions(repo).rerun_failed(run)
    }

    fn branches_named(&self, repo: &Repo, key: &TicketKey) -> Result<Vec<String>, Error> {
        self.repo_branches(repo).branches_named(key)
    }

    fn branches(&self, repo: &Repo, keys: &[TicketKey]) -> Result<Vec<String>, Error> {
        self.repo_branches(repo).branches_within(keys, LIMIT)
    }

    fn branches_within(
        &self,
        repo: &Repo,
        keys: &[TicketKey],
        limit: Duration,
    ) -> Result<Vec<String>, Error> {
        self.repo_branches(repo).branches_within(keys, limit)
    }

    fn open_prs_on(&self, repo: &Repo, branch: &str) -> Result<Vec<String>, Error> {
        self.repo_branches(repo).open_prs_on(branch)
    }

    fn open_pr_on(&self, repo: &Repo, branch: &str) -> Result<Option<String>, Error> {
        self.repo_branches(repo).open_pr_on(branch)
    }

    fn base_merged(&self, repo: &Repo, branch: &str) -> Result<bool, Error> {
        self.repo_branches(repo).base_merged(branch)
    }

    fn delete_branch(&self, repo: &Repo, branch: &str) -> Wrote {
        self.repo_branches(repo).delete_branch(branch)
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
        self.repo_branches(repo)
            .create_pr(branch, base, title, body, draft)
    }

    fn merged_under(
        &self,
        repo: &Repo,
        branch: &str,
        default: &str,
    ) -> Result<Option<(PrNumber, CommitSha)>, Error> {
        self.repo_branches(repo).merged_under(branch, default)
    }

    fn merged_into(&self, repo: &Repo, default: &str) -> Result<Vec<(PrNumber, CommitSha)>, Error> {
        self.repo_branches(repo).merged_into(default)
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
        crate::gitcli::GitCli::clone_https(&url, target, CLONE, self.api.state_dir())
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
        self.host(host).login()
    }

    fn unreadable(&self, host: &str, repo: &RepoSlug) -> Option<Unread> {
        self.host(host).unreadable(repo)
    }

    fn quick_login(&self, host: &str) -> Result<Option<GitLogin>, Failed> {
        self.host(host).quick_login()
    }

    fn quick_repo(&self, host: &str, repo: &RepoSlug) -> Result<(), Failed> {
        self.host(host).quick_repo(repo)
    }

    fn signed_in(&self, host: &str) -> bool {
        self.host(host).signed_in()
    }

    fn unreachable(&self, host: &str) -> bool {
        self.host(host).unreachable()
    }

    fn sign_in(&self, host: &str, token: &str) -> Result<GitLogin, SignInRefused> {
        self.host(host).sign_in(token)
    }

    fn credential(&self, host: &str) -> Option<String> {
        self.host(host).credential()
    }

    fn token_place(&self, host: &str) -> TokenPlace {
        self.host(host).token_place()
    }

    fn token_page(&self, host: &str, note: &str) -> String {
        self.host(host).token_page(note)
    }
}

impl ReleaseFeed for GithubApi {
    fn list(&self, host: &str, repo: &RepoSlug) -> Result<String, Error> {
        self.releases(host, repo).list()
    }

    fn latest(&self, host: &str, repo: &RepoSlug) -> Result<String, Error> {
        self.releases(host, repo).latest()
    }

    fn list_since(
        &self,
        host: &str,
        repo: &RepoSlug,
        etag: Option<String>,
    ) -> Result<(Option<String>, String), Error> {
        self.releases(host, repo).list_since(etag.as_deref())
    }

    fn download(
        &self,
        host: &str,
        repo: &RepoSlug,
        tag: &str,
        name: &str,
        folder: &Path,
    ) -> Result<(), Error> {
        self.releases(host, repo).download(tag, name, folder)
    }
}

pub(super) fn encode(text: &str, slashes: bool) -> String {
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

pub(super) fn names(refs: &Value) -> Vec<String> {
    refs["nodes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|node| node["name"].as_str().map(String::from))
        .collect()
}
