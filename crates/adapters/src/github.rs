use std::path::Path;
use std::time::Duration;

use serde_json::Value;

use crate::gh::Gh;
use prw_core::account::Account;
use prw_core::branches::Branches;
use prw_core::githost::remotepr::Talk;
use prw_core::githost::{
    CheckRun, CommitAuthor, Compared, Detail, Edit, Facts, GitHost, HostComment, HostReview,
    Inline, Keyed, LineComment, MergeMethod, MergedReview, Posted, PrBatch, PrState, ReviewEvent,
    Standing, Summary, Thread, ThreadTalk, Unread, Wrote,
};
use prw_core::hosterror::says_gone;
use prw_core::process::Failed;
use prw_core::prreads::PrReads;
use prw_core::prwrites::PrWrites;
use prw_core::reach::Reach;
use prw_core::releasefeed::ReleaseFeed;
use prw_core::HostError as Error;
use prw_types::commitsha::CommitSha;
use prw_types::gitlogin::{BadGitLogin, GitLogin};
use prw_types::prkey::PrNumber;
use prw_types::reposlug::RepoSlug;
use prw_types::settings::Repo;
use prw_types::ticketkey::TicketKey;

mod account;
mod commentlist;
mod compareanswer;
mod etagged;
mod fields;
mod linelist;
mod postedanswer;
mod pr;
mod pranswer;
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
mod wrote;

use account::AccountAnswer;
use compareanswer::CompareAnswer;
use etagged::Etagged;
use pr::GithubPr;
use pranswer::PrAnswer;
use prquery::PrQuery;
use releaselist::ReleaseList;
use runlist::RunList;
use threads::{RESOLVE, STARTER};
use threadtalkanswer::ThreadTalkAnswer;
use tipanswer::TipAnswer;
use wrote::WriteAnswer;

const LIMIT: Duration = Duration::from_secs(60);

const LOOK: Duration = Duration::from_secs(15);

const REPLY: &str = "mutation($thread: ID!, $body: String!) { addPullRequestReviewThreadReply(input: {pullRequestReviewThreadId: $thread, body: $body}) { comment { url } } }";
const LINE: &str = "query($thread: ID!) { node(id: $thread) { __typename ... on PullRequestReviewThread { isResolved \
    comments(last: 50) { nodes { createdAt body author { login } } } } } }";
const MINIMIZE: &str = "mutation($id: ID!) { minimizeComment(input: {subjectId: $id, classifier: OUTDATED}) { minimizedComment { isMinimized } } }";
const RUNS: &str = "[.check_runs[] | {name: .name, status: .status, conclusion: .conclusion, url: .details_url, sha: .head_sha, started: .started_at, completed: .completed_at}]";
const COMPARED: &str = "{behind: .behind_by, base: .merge_base_commit.sha}";
const FAILED: &str =
    "[.check_runs[] | select(.conclusion == \"failure\" or .conclusion == \"timed_out\")] | length";

pub struct GhCli {
    gh: Gh,
}

impl GhCli {
    pub fn find() -> Result<GhCli, Error> {
        Ok(GhCli { gh: Gh::find()? })
    }

    fn pr<'a>(&'a self, repo: &'a Repo, number: PrNumber) -> GithubPr<'a> {
        GithubPr {
            github: self,
            repo,
            number,
        }
    }

    fn read(&self, repo: &Repo, args: &[&str]) -> Result<String, Error> {
        self.read_on(&repo.host, args)
    }

    fn read_on(&self, host: &str, args: &[&str]) -> Result<String, Error> {
        self.run(host, args, "").map_err(Error::from_failed)
    }

    fn read_within(&self, host: &str, args: &[String], limit: Duration) -> Result<String, Failed> {
        self.gh.call(host, args, limit).map(|reply| reply.out)
    }

    fn look(&self, host: &str, args: &[&str]) -> Result<String, Failed> {
        self.within(host, args, LOOK)
    }

    fn within(&self, host: &str, args: &[&str], limit: Duration) -> Result<String, Failed> {
        let args: Vec<String> = args.iter().map(ToString::to_string).collect();
        self.read_within(host, &args, limit)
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
        fields: &[String],
        limit: Duration,
    ) -> Result<String, Error> {
        let (owner, name) = (repo.repo.owner(), repo.repo.name());
        let mut args = vec![
            "api".to_string(),
            "graphql".into(),
            "-f".into(),
            format!("query={query}"),
            "-f".into(),
            format!("owner={owner}"),
            "-f".into(),
            format!("name={name}"),
        ];
        for field in fields {
            args.extend(["-f".into(), field.clone()]);
        }
        self.read_within(&repo.host, &args, limit)
            .map_err(Error::from_failed)
    }

    fn run(&self, host: &str, args: &[&str], input: &str) -> Result<String, Failed> {
        let args: Vec<String> = args.iter().map(ToString::to_string).collect();
        self.gh
            .call_with_input(host, &args, LIMIT, input)
            .map(|reply| reply.out)
    }

    fn write(&self, repo: &Repo, args: &[&str]) -> Wrote {
        self.write_with_input(repo, args, "")
    }

    fn write_with_input(&self, repo: &Repo, args: &[&str], input: &str) -> Wrote {
        match self.run(&repo.host, args, input) {
            Ok(out) => Wrote::Done(out.trim().to_string()),
            Err(failed) => WriteAnswer::classify(&failed),
        }
    }

    fn graphql(&self, repo: &Repo, query: &str, number: PrNumber) -> Result<String, Error> {
        let (owner, name) = (repo.repo.owner(), repo.repo.name());
        self.read(
            repo,
            &[
                "api",
                "graphql",
                "-f",
                &format!("query={query}"),
                "-f",
                &format!("owner={owner}"),
                "-f",
                &format!("name={name}"),
                "-F",
                &format!("number={number}"),
            ],
        )
    }

    fn parsed(&self, repo: &Repo, args: &[&str]) -> Result<Value, Error> {
        serde_json::from_str(&self.read(repo, args)?).map_err(|why| Error::Json {
            step: "no JSON",
            why,
        })
    }

    fn listed(&self, repo: &Repo, args: &[&str]) -> Result<Vec<Value>, Error> {
        let mut all = vec!["pr", "list", "-R", repo.repo.as_str()];
        all.extend_from_slice(args);
        let listed: Value =
            serde_json::from_str(&self.read(repo, &all)?).map_err(|why| Error::Json {
                step: "the PR list is not read",
                why,
            })?;
        Ok(listed
            .as_array()
            .into_iter()
            .flatten()
            .filter(|one| one["isCrossRepository"] != true)
            .cloned()
            .collect())
    }

    fn asked(&self, host: &str, args: &[&str]) -> Result<String, Unread> {
        self.run(host, args, "").map_err(|failed| Unread {
            reach: failed.reach(),
            why: AccountAnswer::brief(&WriteAnswer::said(&failed)),
        })
    }

    fn refs(&self, repo: &Repo, query: &str, extra: &[(&str, &str)]) -> Result<Value, Error> {
        let (owner, name) = (repo.repo.owner(), repo.repo.name());
        let mut fields = vec![
            format!("query={query}"),
            format!("owner={owner}"),
            format!("name={name}"),
        ];
        fields.extend(extra.iter().map(|(name, value)| format!("{name}={value}")));
        let mut args = vec!["api", "graphql"];
        for field in &fields {
            args.extend(["-f", field]);
        }
        let out = self.read(repo, &args)?;
        let page: Value = serde_json::from_str(&out).map_err(|why| Self::garbled(repo, why))?;
        Ok(page["data"]["repository"]["refs"].clone())
    }

    fn pr_fields(&self, repo: &Repo, number: PrNumber, fields: &str) -> Result<Value, Error> {
        let query = format!(
            "query=query($owner: String!, $name: String!) {{ repository(owner: $owner, name: $name) {{ \
             again: pullRequest(number: {number}) {{ {fields} }} }} }}"
        );
        let (owner, name) = (repo.repo.owner(), repo.repo.name());
        let (owner, name) = (format!("owner={owner}"), format!("name={name}"));
        let args = ["api", "graphql", "-f", &query, "-f", &owner, "-f", &name];
        let mut answer = self.parsed(repo, &args)?;
        Ok(answer["data"]["repository"]["again"].take())
    }
}

impl GitHost for GhCli {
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
        let query = format!("query={STARTER}");
        let out = self.read(
            repo,
            &[
                "api",
                "graphql",
                "-f",
                &query,
                "-f",
                &format!("id={thread}"),
            ],
        )?;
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
        let out = self.read(repo, &["api", &path])?;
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
        self.read(repo, &["api", &path, "--allow-escape-sequences"])
    }

    fn failed_runs(&self, repo: &Repo, head: &CommitSha) -> Result<Vec<String>, Error> {
        let out = self.read(
            repo,
            &[
                "run",
                "list",
                "-R",
                repo.repo.as_str(),
                "--commit",
                head.as_str(),
                "--status",
                "failure",
                "--json",
                "databaseId",
                "--jq",
                ".[].databaseId",
            ],
        )?;
        Ok(out.split_whitespace().map(String::from).collect())
    }

    fn merged_reviews(&self, repo: &Repo, since: &str) -> Result<Vec<MergedReview>, Error> {
        let query = format!("query={}", reviews::MERGED);
        let filter = format!("q=repo:{} is:pr is:merged merged:>={since}", repo.repo);
        let out = self.read(repo, &["api", "graphql", "-f", &query, "-f", &filter])?;
        let found: Value = serde_json::from_str(&out).unwrap_or_default();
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
        let path = format!(
            "repos/{}/commits/{commit}/check-runs?per_page=100",
            repo.repo
        );
        let out = self.read(repo, &["api", &path, "--jq", FAILED])?;
        Ok(out.trim().parse().unwrap_or(0))
    }

    fn my_teams(&self, repo: &Repo) -> Result<Vec<String>, Error> {
        let path = "user/teams?per_page=100";
        let args = ["api", path, "--paginate", "--jq", ".[].slug"];
        let out = self.read(repo, &args)?;
        Ok(out.lines().map(String::from).collect())
    }

    fn open_numbers(&self, repo: &Repo, limit: Duration) -> Result<Vec<PrNumber>, Error> {
        let path = format!("repos/{}/pulls?state=open&per_page=100", repo.repo);
        let args = ["api", &path, "--paginate", "--jq", ".[].number"];
        let out = self
            .within(&repo.host, &args, limit)
            .map_err(Error::from_failed)?;
        Ok(out
            .lines()
            .filter_map(|line| line.trim().parse().ok())
            .collect())
    }

    fn prs(&self, repo: &Repo, numbers: &[PrNumber], limit: Duration) -> Result<PrBatch, Error> {
        let mut all = PrBatch::default();
        for chunk in numbers.chunks(PrBatch::SIZE) {
            let out = self.graphql_within(repo, &PrQuery::of(chunk).text(), &[], limit)?;
            let read = PrAnswer::read(&out).map_err(|why| Self::garbled(repo, why))?;
            let batch = read.batch(chunk);
            all.main = batch.main;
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
        let (query, fields) = (TipAnswer::query(names), TipAnswer::fields(names));
        let out = self.graphql_within(repo, &query, &fields, limit)?;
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
        let args = ["api", &path, "--jq", COMPARED];
        let out = self
            .within(&repo.host, &args, limit)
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
        let (query, thread) = (format!("query={LINE}"), format!("thread={thread}"));
        let answer = self.parsed(repo, &["api", "graphql", "-f", &query, "-f", &thread])?;
        Ok(ThreadTalkAnswer::read(&answer["data"]["node"]))
    }

    fn check_runs(&self, repo: &Repo, commit: &str) -> Result<Vec<CheckRun>, Error> {
        let path = format!(
            "repos/{}/commits/{commit}/check-runs?per_page=100",
            repo.repo
        );
        let out = self.read(repo, &["api", &path, "--jq", RUNS])?;
        RunList::read(&out).map_err(|why| Error::Garbled {
            what: "GitHub's checks".into(),
            why,
        })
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
        let query = format!("query={MINIMIZE}");
        self.write(
            repo,
            &["api", "graphql", "-f", &query, "-f", &format!("id={node}")],
        )
    }

    fn delete_comment(&self, repo: &Repo, id: &str) -> Wrote {
        let path = format!("repos/{}/issues/comments/{id}", repo.repo);
        match self.write(repo, &["api", &path, "-X", "DELETE"]) {
            Wrote::Refused(why) if says_gone(&why.0) => Wrote::Already,
            other => other,
        }
    }

    fn edit_comment(&self, repo: &Repo, id: &str, body: &str) -> Wrote {
        let path = format!("repos/{}/issues/comments/{id}", repo.repo);
        let body = format!("body={}", prw_types::footer::Footer::Short.add(body));
        self.write(repo, &["api", &path, "-X", "PATCH", "-f", &body])
    }

    fn edit_inline(&self, repo: &Repo, id: &str, body: &str) -> Wrote {
        let path = format!("repos/{}/pulls/comments/{id}", repo.repo);
        let body = format!("body={}", prw_types::footer::Footer::Inline.add(body));
        self.write(repo, &["api", &path, "-X", "PATCH", "-f", &body])
    }

    fn resolve(&self, repo: &Repo, thread: &str) -> Wrote {
        let query = format!("query={RESOLVE}");
        self.write(
            repo,
            &[
                "api",
                "graphql",
                "-f",
                &query,
                "-f",
                &format!("id={thread}"),
            ],
        )
    }

    fn rerun_failed(&self, repo: &Repo, run: &str) -> Wrote {
        self.write(
            repo,
            &["run", "rerun", run, "-R", repo.repo.as_str(), "--failed"],
        )
    }

    fn branches_named(&self, repo: &Repo, key: &TicketKey) -> Result<Vec<String>, Error> {
        Ok(names(&self.refs(repo, NAMED, &[("key", key.as_str())])?))
    }

    fn branches(&self, repo: &Repo) -> Result<Vec<String>, Error> {
        let mut found = Vec::new();
        let mut after = String::new();
        for _ in 0..PAGES {
            let extra: Vec<(&str, &str)> = if after.is_empty() {
                vec![]
            } else {
                vec![("after", &after)]
            };
            let refs = self.refs(repo, ALL, &extra)?;
            found.extend(names(&refs));
            let cursor = &refs["pageInfo"]["endCursor"];
            if refs["pageInfo"]["hasNextPage"] != true || !cursor.is_string() {
                break;
            }
            after = cursor.as_str().unwrap_or_default().into();
        }
        Ok(found)
    }

    fn open_prs_on(&self, repo: &Repo, branch: &str) -> Result<Vec<String>, Error> {
        let owner = repo.repo.owner();
        let quoted = encode(branch, false);
        let mut found = Vec::new();
        for side in [format!("base={quoted}"), format!("head={owner}:{quoted}")] {
            let path = format!("repos/{}/pulls?state=open&{side}&per_page=10", repo.repo);
            let out = self.read(repo, &["api", &path, "--jq", ".[].number"])?;
            found.extend(out.split_whitespace().map(String::from));
        }
        found.sort();
        found.dedup();
        Ok(found)
    }

    fn open_pr_on(&self, repo: &Repo, branch: &str) -> Result<Option<String>, Error> {
        let out = self.read(
            repo,
            &[
                "pr",
                "list",
                "--repo",
                repo.repo.as_str(),
                "--head",
                branch,
                "--state",
                "open",
                "--json",
                "url",
                "--jq",
                ".[0].url // empty",
            ],
        )?;
        Ok(Some(out.trim().to_string()).filter(|url| !url.is_empty()))
    }

    fn base_merged(&self, repo: &Repo, branch: &str) -> Result<bool, Error> {
        let out = self.read(
            repo,
            &[
                "pr",
                "list",
                "--repo",
                repo.repo.as_str(),
                "--head",
                branch,
                "--state",
                "all",
                "--limit",
                "10",
                "--json",
                "number,state",
            ],
        )?;
        let found: Value = serde_json::from_str(&out).unwrap_or(Value::Null);
        let all = found.as_array().map(Vec::as_slice).unwrap_or_default();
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
        match self.write(repo, &["api", "-X", "DELETE", &path]) {
            Wrote::Refused(why) if why.0.to_lowercase().contains(MISSING) => Wrote::Already,
            other => other,
        }
    }

    fn create_pr(&self, repo: &Repo, branch: &str, base: &str, title: &str, body: &Path) -> Wrote {
        let wrote = self.write(
            repo,
            &[
                "pr",
                "create",
                "--repo",
                repo.repo.as_str(),
                "--base",
                base,
                "--head",
                branch,
                "--title",
                title,
                "--body-file",
                &body.to_string_lossy(),
            ],
        );
        match wrote {
            Wrote::Done(out) => Wrote::Done(out.lines().last().unwrap_or_default().trim().into()),
            other => other,
        }
    }

    fn merged_under(
        &self,
        repo: &Repo,
        branch: &str,
        default: &str,
    ) -> Result<Option<(PrNumber, CommitSha)>, Error> {
        let fields = "number,state,author,headRefOid,baseRefName,isCrossRepository";
        let own = self.listed(
            repo,
            &[
                "--head", branch, "--state", "all", "--limit", "10", "--json", fields,
            ],
        )?;
        let own: Vec<&Value> = own.iter().collect();
        if own.iter().any(|one| one["state"] == "OPEN") {
            return Ok(None);
        }
        let Some(newest) = own.iter().max_by_key(|one| one["number"].as_u64()) else {
            return Ok(None);
        };
        let by_you = newest["state"] == "MERGED"
            && newest["baseRefName"] == default
            && repo
                .me
                .as_ref()
                .is_some_and(|me| newest["author"]["login"] == me.as_str());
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
        let listed = self.listed(
            repo,
            &[
                "--author",
                me.as_str(),
                "--base",
                default,
                "--state",
                "merged",
                "--limit",
                "30",
                "--json",
                "number,headRefOid,isCrossRepository",
            ],
        )?;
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
        let out = self.read(
            repo,
            &[
                "search",
                "code",
                name,
                "--repo",
                repo.repo.as_str(),
                "--json",
                "path",
                "--limit",
                "1",
            ],
        )?;
        let found: Value = serde_json::from_str(&out).unwrap_or(Value::Null);
        Ok(found.as_array().is_some_and(|list| !list.is_empty()))
    }

    fn clone_repo(&self, repo: &Repo, target: &str) -> Result<(), Failed> {
        let args: Vec<String> = [
            "repo",
            "clone",
            repo.repo.as_str(),
            target,
            "--",
            "--quiet",
            "--no-checkout",
        ]
        .map(String::from)
        .into();
        self.read_within(repo.host_or_default(), &args, CLONE)
            .map(drop)
    }

    fn file_since(
        &self,
        host: &str,
        repo: &RepoSlug,
        path: &str,
        etag: Option<String>,
    ) -> Result<(Option<String>, String), Error> {
        let address = format!("repos/{repo}/contents/{path}");
        let condition = etag.map(|etag| format!("If-None-Match: {etag}"));
        let mut args = vec![
            "api",
            &address,
            "-i",
            "-H",
            "Accept: application/vnd.github.raw",
        ];
        if let Some(condition) = &condition {
            args.extend(["-H", condition]);
        }
        let out = self.read_on(host, &args)?;
        let (etag, body) = Etagged::split(&out);
        Ok((etag, body.to_string()))
    }

    fn login(&self, host: &str) -> Result<GitLogin, Unread> {
        let out = self.asked(host, &["api", "user", "--jq", ".login"])?;
        let trimmed = out.trim();
        if trimmed.is_empty() {
            return Err(Unread {
                why: "gh is not logged in".into(),
                reach: Reach::Answered,
            });
        }
        trimmed.parse().map_err(|why: BadGitLogin| Unread {
            why: why.to_string(),
            reach: Reach::Answered,
        })
    }

    fn unreadable(&self, host: &str, repo: &RepoSlug) -> Option<Unread> {
        self.asked(
            host,
            &["api", &format!("repos/{repo}"), "--jq", "{n: .full_name}"],
        )
        .err()
    }

    fn quick_login(&self, host: &str) -> Result<Option<GitLogin>, Failed> {
        let out = self.look(host, &["api", "user", "--jq", ".login"])?;
        let trimmed = out.trim();
        if trimmed.is_empty() {
            Ok(None)
        } else {
            trimmed
                .parse()
                .map(Some)
                .map_err(|why: BadGitLogin| Failed::Said(why.to_string()))
        }
    }

    fn quick_repo(&self, host: &str, repo: &RepoSlug) -> Result<(), Failed> {
        let path = format!("repos/{repo}");
        self.look(host, &["api", &path, "--jq", ".full_name"])
            .map(drop)
    }

    fn signed_in(&self, host: &str) -> bool {
        self.read_on(host, &["auth", "status"]).is_ok()
    }

    fn unreachable(&self, host: &str) -> bool {
        self.look(host, &["api", "rate_limit"])
            .is_err_and(|failed| failed.is_network())
    }
}

impl ReleaseFeed for GhCli {
    fn list(&self, host: &str, repo: &RepoSlug) -> Result<String, Error> {
        self.read_on(host, &["api", &ReleaseList::path(repo)])
    }

    fn latest(&self, host: &str, repo: &RepoSlug) -> Result<String, Error> {
        self.read_on(host, &["api", &format!("repos/{repo}/releases/latest")])
    }

    fn list_since(
        &self,
        host: &str,
        repo: &RepoSlug,
        etag: Option<String>,
    ) -> Result<(Option<String>, String), Error> {
        let path = ReleaseList::path(repo);
        let condition = etag.map(|etag| format!("If-None-Match: {etag}"));
        let mut args = vec!["api", &path, "-i"];
        if let Some(condition) = &condition {
            args.extend(["-H", condition]);
        }
        let out = self.read_on(host, &args)?;
        let (etag, body) = Etagged::split(&out);
        Ok((etag, body.to_string()))
    }

    fn download(
        &self,
        host: &str,
        repo: &RepoSlug,
        tag: &str,
        name: &str,
        folder: &Path,
    ) -> Result<(), Error> {
        let args: Vec<String> = [
            "release",
            "download",
            tag,
            "-R",
            &format!("{host}/{repo}"),
            "-p",
            name,
            "-D",
            &folder.to_string_lossy(),
            "--clobber",
        ]
        .map(String::from)
        .to_vec();
        self.read_within(host, &args, DOWNLOAD)
            .map(drop)
            .map_err(Error::from_failed)
    }
}

impl PrWrites for GhCli {
    fn note(&self, repo: &Repo, number: PrNumber, body: &str) -> Wrote {
        GitHost::note(self, repo, number, body)
    }

    fn comment(&self, repo: &Repo, number: PrNumber, body: &str) -> Wrote {
        GitHost::comment(self, repo, number, body)
    }

    fn comment_once(&self, repo: &Repo, number: PrNumber, body: &str) -> Wrote {
        GitHost::comment_once(self, repo, number, body)
    }

    fn reply(&self, repo: &Repo, number: PrNumber, thread: &str, body: &str) -> Wrote {
        GitHost::reply(self, repo, number, thread, body)
    }

    fn edit(&self, repo: &Repo, number: PrNumber, edit: &Edit) -> Wrote {
        GitHost::edit(self, repo, number, edit)
    }

    fn set_base(&self, repo: &Repo, number: PrNumber, base: &str) -> Wrote {
        GitHost::set_base(self, repo, number, base)
    }

    fn approve(&self, repo: &Repo, number: PrNumber, head: &CommitSha) -> Wrote {
        GitHost::approve(self, repo, number, head)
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
        GitHost::review(self, repo, number, event, head, body, inline)
    }

    fn edit_review(&self, repo: &Repo, number: PrNumber, id: &str, body: &str) -> Wrote {
        GitHost::edit_review(self, repo, number, id, body)
    }

    fn dismiss(&self, repo: &Repo, number: PrNumber, id: &str, message: &str) -> Wrote {
        GitHost::dismiss(self, repo, number, id, message)
    }

    fn hide_review(&self, repo: &Repo, number: PrNumber, id: &str) -> Wrote {
        GitHost::hide_review(self, repo, number, id)
    }

    fn fold_notes_after_merge(&self, repo: &Repo, number: PrNumber) -> Result<(), Error> {
        GitHost::fold_notes_after_merge(self, repo, number)
    }

    fn fold_old_reviews(&self, repo: &Repo, number: PrNumber, lock: &str) -> Result<(), Error> {
        GitHost::fold_old_reviews(self, repo, number, lock)
    }

    fn ready(&self, repo: &Repo, number: PrNumber) -> Wrote {
        GitHost::ready(self, repo, number)
    }

    fn merge(&self, repo: &Repo, number: PrNumber, method: MergeMethod, head: &CommitSha) -> Wrote {
        GitHost::merge(self, repo, number, method, head)
    }

    fn request_reviewers(&self, repo: &Repo, number: PrNumber, logins: &[GitLogin]) -> Wrote {
        GitHost::request_reviewers(self, repo, number, logins)
    }

    fn remove_reviewers(&self, repo: &Repo, number: PrNumber, logins: &[GitLogin]) -> Wrote {
        GitHost::remove_reviewers(self, repo, number, logins)
    }

    fn minimize(&self, repo: &Repo, node: &str) -> Wrote {
        GitHost::minimize(self, repo, node)
    }

    fn rerun_failed(&self, repo: &Repo, run: &str) -> Wrote {
        GitHost::rerun_failed(self, repo, run)
    }

    fn delete_comment(&self, repo: &Repo, id: &str) -> Wrote {
        GitHost::delete_comment(self, repo, id)
    }

    fn edit_comment(&self, repo: &Repo, id: &str, body: &str) -> Wrote {
        GitHost::edit_comment(self, repo, id, body)
    }

    fn edit_inline(&self, repo: &Repo, id: &str, body: &str) -> Wrote {
        GitHost::edit_inline(self, repo, id, body)
    }

    fn resolve(&self, repo: &Repo, thread: &str) -> Wrote {
        GitHost::resolve(self, repo, thread)
    }
}

impl PrReads for GhCli {
    fn commits(&self, repo: &Repo, number: PrNumber) -> Result<Vec<CommitAuthor>, Error> {
        GitHost::commits(self, repo, number)
    }

    fn facts(&self, repo: &Repo, number: PrNumber) -> Result<Facts, Error> {
        GitHost::facts(self, repo, number)
    }

    fn standing(&self, repo: &Repo, number: PrNumber, id: &str) -> Result<Standing, Error> {
        GitHost::standing(self, repo, number, id)
    }

    fn review_off(&self, repo: &Repo, number: PrNumber, id: &str) -> bool {
        GitHost::review_off(self, repo, number, id)
    }

    fn reviews(&self, repo: &Repo, number: PrNumber) -> Result<Vec<HostReview>, Error> {
        GitHost::reviews(self, repo, number)
    }

    fn posted(&self, repo: &Repo, number: PrNumber) -> Result<Posted, Error> {
        GitHost::posted(self, repo, number)
    }

    fn compare(
        &self,
        repo: &Repo,
        number: PrNumber,
        from: &CommitSha,
        to: &CommitSha,
    ) -> Result<String, Error> {
        GitHost::compare(self, repo, number, from, to)
    }

    fn state(&self, repo: &Repo, number: PrNumber) -> PrState {
        GitHost::state(self, repo, number)
    }

    fn threads(&self, repo: &Repo, number: PrNumber) -> Result<Vec<Thread>, Error> {
        GitHost::threads(self, repo, number)
    }

    fn summary(&self, repo: &Repo, number: PrNumber) -> Result<Summary, Error> {
        GitHost::summary(self, repo, number)
    }

    fn detail(&self, repo: &Repo, number: PrNumber) -> Result<Detail, Error> {
        GitHost::detail(self, repo, number)
    }

    fn diff(&self, repo: &Repo, number: PrNumber) -> Result<String, Error> {
        GitHost::diff(self, repo, number)
    }

    fn conversation(&self, repo: &Repo, number: PrNumber) -> Result<Vec<HostComment>, Error> {
        GitHost::conversation(self, repo, number)
    }

    fn line_comments(&self, repo: &Repo, number: PrNumber) -> Result<Vec<LineComment>, Error> {
        GitHost::line_comments(self, repo, number)
    }

    fn files(&self, repo: &Repo, number: PrNumber) -> Result<Vec<String>, Error> {
        GitHost::files(self, repo, number)
    }

    fn thread_starter(&self, repo: &Repo, thread: &str) -> Result<Option<GitLogin>, Error> {
        GitHost::thread_starter(self, repo, thread)
    }

    fn comment_author(&self, repo: &Repo, id: &str) -> Result<Option<GitLogin>, Error> {
        GitHost::comment_author(self, repo, id)
    }

    fn thread_talk(&self, repo: &Repo, thread: &str) -> Result<Option<ThreadTalk>, Error> {
        GitHost::thread_talk(self, repo, thread)
    }

    fn job_log(&self, repo: &Repo, id: &str) -> Result<String, Error> {
        GitHost::job_log(self, repo, id)
    }

    fn failed_runs(&self, repo: &Repo, head: &CommitSha) -> Result<Vec<String>, Error> {
        GitHost::failed_runs(self, repo, head)
    }

    fn merged_reviews(&self, repo: &Repo, since: &str) -> Result<Vec<MergedReview>, Error> {
        GitHost::merged_reviews(self, repo, since)
    }

    fn failed_checks(&self, repo: &Repo, commit: &str) -> Result<u64, Error> {
        GitHost::failed_checks(self, repo, commit)
    }

    fn check_runs(&self, repo: &Repo, commit: &str) -> Result<Vec<CheckRun>, Error> {
        GitHost::check_runs(self, repo, commit)
    }

    fn my_teams(&self, repo: &Repo) -> Result<Vec<String>, Error> {
        GitHost::my_teams(self, repo)
    }

    fn talk(&self, repo: &Repo, number: PrNumber) -> Result<Talk, Error> {
        GitHost::talk(self, repo, number)
    }

    fn behind(
        &self,
        repo: &Repo,
        tip: &str,
        head: &str,
        limit: Duration,
    ) -> Result<Compared, Error> {
        GitHost::behind(self, repo, tip, head, limit)
    }
}

impl Branches for GhCli {
    fn branches_named(&self, repo: &Repo, key: &TicketKey) -> Result<Vec<String>, Error> {
        GitHost::branches_named(self, repo, key)
    }

    fn branches(&self, repo: &Repo) -> Result<Vec<String>, Error> {
        GitHost::branches(self, repo)
    }

    fn open_prs_on(&self, repo: &Repo, branch: &str) -> Result<Vec<String>, Error> {
        GitHost::open_prs_on(self, repo, branch)
    }

    fn delete_branch(&self, repo: &Repo, branch: &str) -> Wrote {
        GitHost::delete_branch(self, repo, branch)
    }

    fn create_pr(&self, repo: &Repo, branch: &str, base: &str, title: &str, body: &Path) -> Wrote {
        GitHost::create_pr(self, repo, branch, base, title, body)
    }

    fn release_list(&self, host: &str, repo: &RepoSlug) -> Result<String, Error> {
        ReleaseFeed::list(self, host, repo)
    }

    fn latest_release(&self, host: &str, repo: &RepoSlug) -> Result<String, Error> {
        ReleaseFeed::latest(self, host, repo)
    }

    fn release_list_since(
        &self,
        host: &str,
        repo: &RepoSlug,
        etag: Option<String>,
    ) -> Result<(Option<String>, String), Error> {
        ReleaseFeed::list_since(self, host, repo, etag)
    }

    fn file_since(
        &self,
        host: &str,
        repo: &RepoSlug,
        path: &str,
        etag: Option<String>,
    ) -> Result<(Option<String>, String), Error> {
        GitHost::file_since(self, host, repo, path, etag)
    }

    fn download(
        &self,
        host: &str,
        repo: &RepoSlug,
        tag: &str,
        name: &str,
        folder: &Path,
    ) -> Result<(), Error> {
        ReleaseFeed::download(self, host, repo, tag, name, folder)
    }

    fn clone_repo(&self, repo: &Repo, target: &str) -> Result<(), Failed> {
        GitHost::clone_repo(self, repo, target)
    }

    fn open_prs(&self, repo: &Repo) -> Result<Vec<Value>, Error> {
        let out = self.read(
            repo,
            &[
                "pr",
                "list",
                "--repo",
                repo.repo.as_str(),
                "--state",
                "open",
                "--limit",
                "100",
                "--json",
                "number,title,author,headRefName",
            ],
        )?;
        Ok(serde_json::from_str(&out).unwrap_or_default())
    }

    fn open_pr_on(&self, repo: &Repo, branch: &str) -> Result<Option<String>, Error> {
        GitHost::open_pr_on(self, repo, branch)
    }

    fn base_merged(&self, repo: &Repo, branch: &str) -> Result<bool, Error> {
        GitHost::base_merged(self, repo, branch)
    }

    fn code_holds(&self, repo: &Repo, name: &str) -> Result<bool, Error> {
        GitHost::code_holds(self, repo, name)
    }

    fn merged_under(
        &self,
        repo: &Repo,
        branch: &str,
        default: &str,
    ) -> Result<Option<(PrNumber, CommitSha)>, Error> {
        GitHost::merged_under(self, repo, branch, default)
    }

    fn merged_into(&self, repo: &Repo, default: &str) -> Result<Vec<(PrNumber, CommitSha)>, Error> {
        GitHost::merged_into(self, repo, default)
    }
}

impl Account for GhCli {
    fn login(&self, host: &str) -> Result<GitLogin, Unread> {
        GitHost::login(self, host)
    }

    fn unreadable(&self, host: &str, repo: &RepoSlug) -> Option<Unread> {
        GitHost::unreadable(self, host, repo)
    }

    fn searched(&self, host: &str, query: &str, fields: &[&'static str]) -> Result<String, Error> {
        let mut cols = vec![".repository_url".to_string()];
        cols.extend(fields.iter().map(|field| format!(".{field}")));
        let jq = format!(".items[] | [{}] | @tsv", cols.join(", "));
        self.read_on(
            host,
            &[
                "api",
                "search/issues",
                "--paginate",
                "-X",
                "GET",
                "-f",
                &format!("q={query}"),
                "-f",
                "per_page=100",
                "--jq",
                &jq,
            ],
        )
        .map_err(AccountAnswer::brief_error)
    }

    fn searched_prs(&self, host: &str, query: &str) -> Result<Vec<Value>, Error> {
        let mut found = Vec::new();
        let mut after = String::new();
        let search = format!("query={SEARCH}");
        let asked = format!("q={query}");
        for _ in 0..SEARCH_PAGES {
            let cursor = format!("after={after}");
            let mut args = vec!["api", "graphql", "-f", &search, "-f", &asked];
            if !after.is_empty() {
                args.extend(["-f", &cursor]);
            }
            let out = self
                .read_on(host, &args)
                .map_err(AccountAnswer::brief_error)?;
            let page: Value = serde_json::from_str(&out).map_err(|why| Error::Garbled {
                what: format!("GitHub's search answer on {host} is no JSON"),
                why,
            })?;
            let search = &page["data"]["search"];
            found.extend(search["nodes"].as_array().into_iter().flatten().cloned());
            let next = &search["pageInfo"]["endCursor"];
            if search["pageInfo"]["hasNextPage"] != true || !next.is_string() {
                break;
            }
            after = next.as_str().unwrap_or_default().into();
        }
        Ok(found)
    }

    fn visible(&self, host: &str) -> Result<String, Error> {
        self.read_on(
            host,
            &[
                "api",
                "user/repos?per_page=100&sort=pushed&affiliation=owner,collaborator,organization_member",
                "--paginate",
                "--jq",
                r".[] | select(.archived | not) | [.full_name, (.private | tostring)] | @tsv",
            ],
        )
        .map_err(AccountAnswer::brief_error)
    }

    fn quick_login(&self, host: &str) -> Result<Option<GitLogin>, Failed> {
        GitHost::quick_login(self, host)
    }

    fn quick_repo(&self, host: &str, repo: &RepoSlug) -> Result<(), Failed> {
        GitHost::quick_repo(self, host, repo)
    }

    fn signed_in(&self, host: &str) -> bool {
        GitHost::signed_in(self, host)
    }

    fn unreachable(&self, host: &str) -> bool {
        GitHost::unreachable(self, host)
    }
}

const NAMED: &str = "query($owner: String!, $name: String!, $key: String!) { repository(owner: $owner, name: $name) \
    { refs(refPrefix: \"refs/heads/\", query: $key, first: 100) { nodes { name } } } }";
const ALL: &str = "query($owner: String!, $name: String!, $after: String) { repository(owner: $owner, name: $name) \
    { refs(refPrefix: \"refs/heads/\", first: 100, after: $after) { pageInfo { hasNextPage endCursor } nodes { name } } } }";
const PAGES: usize = 20;
const SEARCH: &str = "query($q: String!, $after: String) { search(query: $q, type: ISSUE, first: 100, after: $after) \
    { pageInfo { hasNextPage endCursor } nodes { ... on PullRequest { number title url closedAt mergedAt headRefName body \
    repository { nameWithOwner } } } } }";
const SEARCH_PAGES: usize = 10;

const MISSING: &str = "reference does not exist";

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
