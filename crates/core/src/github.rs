//! GitHub, owned: the one type that reads and writes it. It finds `gh` once, holds the one limit and the one wording
//! for a call that did not answer, and every write answers one closed `Wrote`. A crate that wants something on GitHub
//! asks this type; no other crate runs `gh`. Its stand-in in tests is the testkit's fake `gh` on PATH.
#![allow(clippy::disallowed_methods)] // core owns the outside world
use std::fmt;
use std::time::Duration;

use serde_json::Value;

use crate::footer;
use crate::gh::{says_network, Failed, Gh};
use crate::process::STOPPED;
use crate::settings::Repo;

/// The limit of every call to GitHub (`PRW_GH_LIMIT_MS` shortens it for tests).
const LIMIT: Duration = Duration::from_secs(60);

const REPLY: &str = "mutation($thread: ID!, $body: String!) { addPullRequestReviewThreadReply(input: {pullRequestReviewThreadId: $thread, body: $body}) { comment { url } } }";
const MINIMIZE: &str = "mutation($id: ID!) { minimizeComment(input: {subjectId: $id, classifier: OUTDATED}) { minimizedComment { isMinimized } } }";

/// Why a write did not land, on one line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Why(pub String);

impl fmt::Display for Why {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(&self.0)
    }
}

/// How one write ended, parsed once from what `gh` said.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Wrote {
    /// It took the write, and here is its id (empty when GitHub gives none).
    Done(String),
    /// The target was as wanted already: nothing was written.
    Already,
    /// It may have landed (the call was killed or lost its answer): read before any retry.
    Unsure(Why),
    /// It never left this Mac: the next check tries again.
    Unreached(Why),
    /// GitHub's answer is no: the owner decides.
    Refused(Why),
}

impl Wrote {
    /// `Done` and `Already` are done: the id (empty for `Already`). Every other end is its words.
    pub fn landed(self) -> Result<String, String> {
        match self {
            Wrote::Done(id) => Ok(id),
            Wrote::Already => Ok(String::new()),
            Wrote::Unsure(why) | Wrote::Unreached(why) | Wrote::Refused(why) => Err(why.0),
        }
    }
}

/// What a failed call says in the words of one line.
fn said(failed: &Failed) -> String {
    match failed {
        Failed::TimedOut => "gh did not answer in time".into(),
        Failed::Said(why) => why.clone(),
    }
}

/// The words of a call that may have reached GitHub before its answer was lost.
const MAY_HAVE_LANDED: [&str; 3] = ["timed out", "i/o timeout", "connection reset"];

/// What a failed write is: killed or answer lost (`Unsure`), never left this Mac (`Unreached`), or an answer (`Refused`).
fn classify(failed: Failed) -> Wrote {
    let why = Why(said(&failed));
    let low = why.0.to_lowercase();
    match failed {
        Failed::TimedOut => Wrote::Unsure(why),
        Failed::Said(_) if low.contains(STOPPED) => Wrote::Unsure(why),
        Failed::Said(_) if MAY_HAVE_LANDED.iter().any(|words| low.contains(words)) => {
            Wrote::Unsure(why)
        }
        Failed::Said(_) if low.contains("cannot run") || says_network(&low) => {
            Wrote::Unreached(why)
        }
        Failed::Said(_) => Wrote::Refused(why),
    }
}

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
        self.run(repo, args).map_err(|failed| said(&failed))
    }

    fn run(&self, repo: &Repo, args: &[&str]) -> Result<String, Failed> {
        let args: Vec<String> = args.iter().map(ToString::to_string).collect();
        self.gh
            .call(&repo.host, &args, LIMIT)
            .map(|reply| reply.out)
    }

    fn write(&self, repo: &Repo, args: &[&str]) -> Wrote {
        match self.run(repo, args) {
            Ok(out) => Wrote::Done(out.trim().to_string()),
            Err(failed) => classify(failed),
        }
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

#[cfg(test)]
mod tests {
    use super::{classify, Failed, Wrote};
    use crate::process::STOPPED;

    fn said(words: &str) -> Wrote {
        classify(Failed::Said(words.into()))
    }

    #[test]
    fn a_killed_call_may_have_landed() {
        assert!(matches!(classify(Failed::TimedOut), Wrote::Unsure(_)));
        assert!(matches!(said(&format!("gh {STOPPED}")), Wrote::Unsure(_)));
        assert!(matches!(said("read tcp: i/o timeout"), Wrote::Unsure(_)));
    }

    #[test]
    fn a_call_that_never_left_this_mac_is_unreached() {
        assert!(matches!(
            said("gh cannot run: no such file"),
            Wrote::Unreached(_)
        ));
        assert!(matches!(
            said("dial tcp: no such host"),
            Wrote::Unreached(_)
        ));
    }

    #[test]
    fn githubs_no_is_a_refusal() {
        assert!(matches!(
            said("HTTP 422: Validation Failed"),
            Wrote::Refused(_)
        ));
    }

    #[test]
    fn only_done_and_already_are_landed() {
        assert_eq!(Wrote::Done("7".into()).landed(), Ok("7".into()));
        assert_eq!(Wrote::Already.landed(), Ok(String::new()));
        assert_eq!(said("HTTP 422").landed(), Err("HTTP 422".into()));
    }
}
