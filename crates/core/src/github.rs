//! GitHub, owned: the one type that reads and writes it. It finds `gh` once, holds the one limit and the one wording
//! for a call that did not answer, and every write answers one closed `Wrote`. A crate that wants something on GitHub
//! asks this type; no other crate runs `gh`. Its stand-in in tests is the testkit's fake `gh` on PATH.
#![allow(clippy::disallowed_methods)] // core owns the outside world
use std::time::Duration;

use serde_json::Value;

use crate::footer;
use crate::gh::{Failed, Gh};
use crate::settings::Repo;

mod account;
mod branches;
mod create;
mod downloads;
mod first;
mod hide;
mod merge;
mod reviews;
mod state;
mod threads;
mod view;
mod wrote;

pub use hide::outdated;
pub use reviews::{Facts, Inline, Standing};
pub use state::PrState;
pub use threads::Thread;
pub use wrote::{Why, Wrote};

use wrote::{classify, said};

/// The limit of every call to GitHub (`PRW_GH_LIMIT_MS` shortens it for tests).
const LIMIT: Duration = Duration::from_secs(60);

/// The limit of a look at whether a host answers at all.
const LOOK: Duration = Duration::from_secs(15);

const REPLY: &str = "mutation($thread: ID!, $body: String!) { addPullRequestReviewThreadReply(input: {pullRequestReviewThreadId: $thread, body: $body}) { comment { url } } }";
const MINIMIZE: &str = "mutation($id: ID!) { minimizeComment(input: {subjectId: $id, classifier: OUTDATED}) { minimizedComment { isMinimized } } }";

pub struct Github {
    gh: Gh,
}

impl Github {
    /// Finds `gh`: on PATH, else where Homebrew and the installers put it.
    pub fn find() -> Result<Github, String> {
        Ok(Github { gh: Gh::find()? })
    }

    /// One PR of a repo, so no method takes the pair again.
    pub fn pr<'a>(&'a self, repo: &'a Repo, number: u64) -> GithubPr<'a> {
        GithubPr {
            github: self,
            repo,
            number,
        }
    }

    /// `gh <args>` on the repo's host: its stdout, or why not.
    pub fn read(&self, repo: &Repo, args: &[&str]) -> Result<String, String> {
        self.read_on(&repo.host, args)
    }

    /// `gh <args>` on `host` (github.com when empty): its stdout, or why not.
    pub fn read_on(&self, host: &str, args: &[&str]) -> Result<String, String> {
        self.run(host, args, "").map_err(|failed| said(&failed))
    }

    /// `gh <args>` on `host`, killed after `limit`: its stdout, or how it failed. A read that keeps its own clock (the
    /// check's, which stops at its limit) asks this.
    pub fn read_within(
        &self,
        host: &str,
        args: &[String],
        limit: Duration,
    ) -> Result<String, Failed> {
        self.gh.call(host, args, limit).map(|reply| reply.out)
    }

    /// A quick look at `host`: `gh <args>` with a short limit, its stdout or how it failed.
    pub fn look(&self, host: &str, args: &[&str]) -> Result<String, Failed> {
        let args: Vec<String> = args.iter().map(ToString::to_string).collect();
        self.read_within(host, &args, LOOK)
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

    /// A write whose body goes on stdin (`--input -`).
    fn write_with_input(&self, repo: &Repo, args: &[&str], input: &str) -> Wrote {
        match self.run(&repo.host, args, input) {
            Ok(out) => Wrote::Done(out.trim().to_string()),
            Err(failed) => classify(failed),
        }
    }

    /// A GraphQL query on the repo that takes `$owner`, `$name` and `$number` (the PR's): the answer as text.
    fn graphql(&self, repo: &Repo, query: &str, number: u64) -> Result<String, String> {
        let (owner, name) = repo.repo.split_once('/').unwrap_or_default();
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

    /// Fold the comment or review with this node id away as outdated.
    pub fn minimize(&self, repo: &Repo, node: &str) -> Wrote {
        let query = format!("query={MINIMIZE}");
        self.write(
            repo,
            &["api", "graphql", "-f", &query, "-f", &format!("id={node}")],
        )
    }

    /// The merged PR of yours that `branch` belonged to, when no PR is open on it: its number and last head. None when
    /// an open PR has the branch, none ever had it, or its newest PR is someone else's or did not merge into `default`.
    pub fn merged_under(
        &self,
        repo: &Repo,
        branch: &str,
        default: &str,
    ) -> Result<Option<(u64, String)>, String> {
        let fields = "number,state,author,headRefOid,baseRefName,isCrossRepository";
        let listed = self.read(
            repo,
            &[
                "pr", "list", "-R", &repo.repo, "--head", branch, "--state", "all", "--limit",
                "10", "--json", fields,
            ],
        )?;
        let listed: Value = serde_json::from_str(&listed).map_err(|why| why.to_string())?;
        let own: Vec<&Value> = listed
            .as_array()
            .into_iter()
            .flatten()
            .filter(|one| one["isCrossRepository"] != true)
            .collect();
        if own.iter().any(|one| one["state"] == "OPEN") {
            return Ok(None);
        }
        let Some(newest) = own.iter().max_by_key(|one| one["number"].as_u64()) else {
            return Ok(None);
        };
        let by_you = newest["state"] == "MERGED"
            && newest["baseRefName"] == default
            && newest["author"]["login"] == repo.me.as_str();
        Ok(by_you.then(|| {
            (
                newest["number"].as_u64().unwrap_or(0),
                newest["headRefOid"]
                    .as_str()
                    .unwrap_or_default()
                    .to_string(),
            )
        }))
    }
}

/// One PR on GitHub: its repo and number are held, so a method asks only for what is new.
pub struct GithubPr<'a> {
    github: &'a Github,
    repo: &'a Repo,
    number: u64,
}

impl GithubPr<'_> {
    /// A comment on the PR's conversation with the `footer` on it: what PR Watch says in its own name.
    pub fn note(&self, body: &str) -> Wrote {
        self.comment(&footer::add(body, footer::SHORT))
    }

    /// One comment in the PR's conversation (`body` is posted as it is: the caller frames it, see `footer`).
    pub fn comment(&self, body: &str) -> Wrote {
        let path = format!("repos/{}/issues/{}/comments", self.repo.repo, self.number);
        self.github.write(
            self.repo,
            &["api", &path, "--jq", ".id", "-f", &format!("body={body}")],
        )
    }

    /// One reply in a review thread (`thread` is its node id); the `footer` goes on at the end.
    pub fn reply(&self, thread: &str, body: &str) -> Wrote {
        let body = footer::add(body, footer::SHORT);
        self.github.write(
            self.repo,
            &[
                "api",
                "graphql",
                "-f",
                &format!("query={REPLY}"),
                "-f",
                &format!("thread={thread}"),
                "-f",
                &format!("body={body}"),
            ],
        )
    }

    /// `gh pr edit <number> --base <base>`: the write that moves a stranded PR onto main.
    pub fn set_base(&self, base: &str) -> Wrote {
        let number = self.number.to_string();
        self.github.write(
            self.repo,
            &["pr", "edit", &number, "-R", &self.repo.repo, "--base", base],
        )
    }

    /// The commits of the PR (the first 100) as (GitHub login, author email) each: who made them. A commit GitHub
    /// cannot tie to an account has no login.
    pub fn commits(&self) -> Result<Vec<(String, String)>, String> {
        let path = format!(
            "repos/{}/pulls/{}/commits?per_page=100",
            self.repo.repo, self.number
        );
        let listed: Value = serde_json::from_str(&self.github.read(self.repo, &["api", &path])?)
            .map_err(|why| why.to_string())?;
        let text = |commit: &Value, at: &[&str]| {
            at.iter()
                .fold(commit, |here, name| &here[*name])
                .as_str()
                .unwrap_or_default()
                .to_string()
        };
        Ok(listed
            .as_array()
            .into_iter()
            .flatten()
            .map(|commit| {
                (
                    text(commit, &["author", "login"]),
                    text(commit, &["commit", "author", "email"]),
                )
            })
            .collect())
    }
}
