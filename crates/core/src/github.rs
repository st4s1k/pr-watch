#![allow(clippy::disallowed_methods)]
use std::path::Path;
use std::time::Duration;

use serde_json::Value;

use crate::gh::{Failed, Gh};
use crate::githuberror::says_gone;
use crate::settings::Repo;
use crate::GithubError as Error;
use account::{brief, brief_error};
use threads::{RESOLVE, STARTER};

mod account;
mod edit;
mod pr;
mod reviews;
mod state;
mod threads;
mod wrote;

pub use account::Unread;
pub use edit::Edit;
pub use pr::outdated;
pub use reviews::{Facts, Inline, Standing};
pub use state::PrState;
pub use threads::Thread;
pub use wrote::{Why, Wrote};

pub use pr::GithubPr;
use wrote::{classify, said};

const LIMIT: Duration = Duration::from_secs(60);

const LOOK: Duration = Duration::from_secs(15);

const REPLY: &str = "mutation($thread: ID!, $body: String!) { addPullRequestReviewThreadReply(input: {pullRequestReviewThreadId: $thread, body: $body}) { comment { url } } }";
const MINIMIZE: &str = "mutation($id: ID!) { minimizeComment(input: {subjectId: $id, classifier: OUTDATED}) { minimizedComment { isMinimized } } }";

pub struct Github {
    gh: Gh,
}

impl Github {
    pub fn find() -> Result<Github, Error> {
        Ok(Github { gh: Gh::find()? })
    }

    pub fn pr<'a>(&'a self, repo: &'a Repo, number: u64) -> GithubPr<'a> {
        GithubPr {
            github: self,
            repo,
            number,
        }
    }

    pub fn read(&self, repo: &Repo, args: &[&str]) -> Result<String, Error> {
        self.read_on(&repo.host, args)
    }

    pub fn read_on(&self, host: &str, args: &[&str]) -> Result<String, Error> {
        self.run(host, args, "").map_err(Error::from_gh)
    }

    pub fn read_within(
        &self,
        host: &str,
        args: &[String],
        limit: Duration,
    ) -> Result<String, Failed> {
        self.gh.call(host, args, limit).map(|reply| reply.out)
    }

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

    fn write_with_input(&self, repo: &Repo, args: &[&str], input: &str) -> Wrote {
        match self.run(&repo.host, args, input) {
            Ok(out) => Wrote::Done(out.trim().to_string()),
            Err(failed) => classify(failed),
        }
    }

    fn graphql(&self, repo: &Repo, query: &str, number: u64) -> Result<String, Error> {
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

    pub fn minimize(&self, repo: &Repo, node: &str) -> Wrote {
        let query = format!("query={MINIMIZE}");
        self.write(
            repo,
            &["api", "graphql", "-f", &query, "-f", &format!("id={node}")],
        )
    }

    pub fn merged_under(
        &self,
        repo: &Repo,
        branch: &str,
        default: &str,
    ) -> Result<Option<(u64, String)>, Error> {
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

    pub fn merged_into(&self, repo: &Repo, default: &str) -> Result<Vec<(u64, String)>, Error> {
        let listed = self.listed(
            repo,
            &[
                "--author",
                &repo.me,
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
            .map(|one| {
                (
                    one["number"].as_u64().unwrap_or(0),
                    one["headRefOid"].as_str().unwrap_or_default().to_string(),
                )
            })
            .collect())
    }

    fn listed(&self, repo: &Repo, args: &[&str]) -> Result<Vec<Value>, Error> {
        let mut all = vec!["pr", "list", "-R", &repo.repo];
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
            why: brief(said(&failed)),
        })
    }

    pub fn login(&self, host: &str) -> Result<String, Unread> {
        self.asked(host, &["api", "user", "--jq", ".login"])
            .map(|out| out.trim().to_string())
    }

    pub fn unreadable(&self, host: &str, repo: &str) -> Option<Unread> {
        self.asked(
            host,
            &["api", &format!("repos/{repo}"), "--jq", "{n: .full_name}"],
        )
        .err()
    }

    pub fn searched(&self, host: &str, query: &str, date: &str) -> Result<String, Error> {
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
                &format!(".items[] | [.repository_url, .{date}] | @tsv"),
            ],
        )
        .map_err(brief_error)
    }

    pub fn visible(&self, host: &str) -> Result<String, Error> {
        self.read_on(
            host,
            &[
                "api",
                "user/repos?per_page=100&sort=pushed&affiliation=owner,collaborator,organization_member",
                "--paginate",
                "--jq",
                r#".[] | select(.archived | not) | [.full_name, (.private | tostring)] | @tsv"#,
            ],
        )
        .map_err(brief_error)
    }

    pub fn signed_in(&self, host: &str) -> bool {
        self.read_on(host, &["auth", "status"]).is_ok()
    }

    pub fn unreachable(&self, host: &str) -> bool {
        self.look(host, &["api", "rate_limit"])
            .is_err_and(|failed| failed.is_network())
    }

    fn refs(&self, repo: &Repo, query: &str, extra: &[(&str, &str)]) -> Result<Value, Error> {
        let (owner, name) = repo.repo.split_once('/').unwrap_or(("", &repo.repo));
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
        let page: Value = serde_json::from_str(&out).map_err(|why| Error::Garbled {
            what: format!("GitHub's answer for {} is no JSON", repo.name),
            why,
        })?;
        Ok(page["data"]["repository"]["refs"].clone())
    }

    pub fn branches_named(&self, repo: &Repo, key: &str) -> Result<Vec<String>, Error> {
        Ok(names(&self.refs(repo, NAMED, &[("key", key)])?))
    }

    pub fn branches(&self, repo: &Repo) -> Result<Vec<String>, Error> {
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

    pub fn open_prs_on(&self, repo: &Repo, branch: &str) -> Result<Vec<String>, Error> {
        let owner = repo.repo.split('/').next().unwrap_or_default();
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

    pub fn delete_branch(&self, repo: &Repo, branch: &str) -> Wrote {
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

    pub fn create_pr(
        &self,
        repo: &Repo,
        branch: &str,
        base: &str,
        title: &str,
        body: &Path,
    ) -> Wrote {
        let wrote = self.write(
            repo,
            &[
                "pr",
                "create",
                "--repo",
                &repo.repo,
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

    pub fn download(
        &self,
        host: &str,
        repo: &str,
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
            .map_err(Error::from_gh)
    }

    pub fn clone_repo(&self, repo: &Repo, target: &str) -> Result<(), Failed> {
        let args: Vec<String> = [
            "repo",
            "clone",
            &repo.repo,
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

    pub fn rerun_failed(&self, repo: &Repo, run: &str) -> Wrote {
        self.write(repo, &["run", "rerun", run, "-R", &repo.repo, "--failed"])
    }

    pub fn delete_comment(&self, repo: &Repo, id: &str) -> Wrote {
        let path = format!("repos/{}/issues/comments/{id}", repo.repo);
        match self.write(repo, &["api", &path, "-X", "DELETE"]) {
            Wrote::Refused(why) if says_gone(&why.0) => Wrote::Already,
            other => other,
        }
    }

    pub fn edit_comment(&self, repo: &Repo, id: &str, body: &str) -> Wrote {
        let path = format!("repos/{}/issues/comments/{id}", repo.repo);
        let body = format!("body={}", crate::footer::Footer::Short.add(body));
        self.write(repo, &["api", &path, "-X", "PATCH", "-f", &body])
    }

    pub fn thread_starter(&self, repo: &Repo, thread: &str) -> Result<Option<String>, Error> {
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
                .map(str::to_string),
        )
    }

    pub fn resolve(&self, repo: &Repo, thread: &str) -> Wrote {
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

    pub fn open_prs(&self, repo: &Repo) -> Result<Vec<Value>, Error> {
        let out = self.read(
            repo,
            &[
                "pr",
                "list",
                "--repo",
                &repo.repo,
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

    pub fn open_pr_on(&self, repo: &Repo, branch: &str) -> Result<Option<String>, Error> {
        let out = self.read(
            repo,
            &[
                "pr",
                "list",
                "--repo",
                &repo.repo,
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

    pub fn code_holds(&self, repo: &Repo, name: &str) -> Result<bool, Error> {
        let out = self.read(
            repo,
            &[
                "search", "code", name, "--repo", &repo.repo, "--json", "path", "--limit", "1",
            ],
        )?;
        let found: Value = serde_json::from_str(&out).unwrap_or(Value::Null);
        Ok(found.as_array().is_some_and(|list| !list.is_empty()))
    }

    pub fn failed_runs(&self, repo: &Repo, head: &str) -> Result<Vec<String>, Error> {
        let out = self.read(
            repo,
            &[
                "run",
                "list",
                "-R",
                &repo.repo,
                "--commit",
                head,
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
}

const NAMED: &str = "query($owner: String!, $name: String!, $key: String!) { repository(owner: $owner, name: $name) \
    { refs(refPrefix: \"refs/heads/\", query: $key, first: 100) { nodes { name } } } }";
const ALL: &str = "query($owner: String!, $name: String!, $after: String) { repository(owner: $owner, name: $name) \
    { refs(refPrefix: \"refs/heads/\", first: 100, after: $after) { pageInfo { hasNextPage endCursor } nodes { name } } } }";
const PAGES: usize = 20;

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

const DOWNLOAD: Duration = Duration::from_secs(900);

const CLONE: Duration = Duration::from_secs(600);
