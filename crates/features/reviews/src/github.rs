//! What a review pass writes on GitHub and reads from it, through gh. Every comment goes out through `footer`, once.
//! Each call answers its text or one line saying why GitHub did not take it.
use std::time::Duration;

use prw_core::footer;
use prw_core::gh::{Failed, Gh};
use prw_core::github::Github;
use prw_core::settings::Repo;
use serde_json::{json, Value};

const LIMIT: Duration = Duration::from_secs(60);

/// A PR as GitHub says it is now.
pub struct Facts {
    pub open: bool,
    pub head: String,
    pub author: String,
    pub base: String,
}

/// An inline comment of a review: where, and its text.
pub struct Inline {
    pub path: String,
    pub line: u64,
    pub body: String,
}

/// One thread of the PR, as the review lists it.
pub struct Thread {
    pub id: String,
    pub resolved_by: Option<String>,
    pub outdated: bool,
    pub place: String,
    /// Every comment of the thread, oldest first: author and first line.
    pub comments: Vec<(String, String)>,
}

impl Thread {
    /// Whether a thread that `me` began is still open.
    pub fn any_open(threads: &[Thread], me: &str) -> bool {
        threads.iter().any(|thread| {
            thread.resolved_by.is_none()
                && thread
                    .comments
                    .first()
                    .is_some_and(|(author, _)| author == me)
        })
    }
}

fn say(failed: Failed) -> String {
    match failed {
        Failed::TimedOut => "GitHub did not answer in time".into(),
        Failed::Said(line) => line,
    }
}

#[allow(clippy::disallowed_methods)] // stray until github-owner
fn call(repo: &Repo, args: &[&str]) -> Result<String, String> {
    let args: Vec<String> = args.iter().map(ToString::to_string).collect();
    Gh::find()?
        .call(&repo.host, &args, LIMIT)
        .map(|reply| reply.out)
        .map_err(say)
}

fn field(name: &str, value: &str) -> String {
    format!("{name}={value}")
}

pub fn facts(repo: &Repo, number: u64) -> Result<Facts, String> {
    let path = format!("repos/{}/pulls/{number}", repo.repo);
    let jq = "[.state,.head.sha,.user.login,.base.ref]|@tsv";
    let out = call(repo, &["api", &path, "--jq", jq])?;
    let mut parts = out.trim().split('\t').map(str::to_string);
    let mut next = || parts.next().unwrap_or_default();
    Ok(Facts {
        open: next() == "open",
        head: next(),
        author: next(),
        base: next(),
    })
}

/// A review: `event` (REQUEST_CHANGES, COMMENT or APPROVE) with a body and inline comments; the id GitHub gave it.
/// The body goes up as JSON on stdin: gh's `-f comments[][path]` fields mix up the comments (and drop fields) when
/// there is more than one.
#[allow(clippy::disallowed_methods)] // stray until github-owner
pub fn review(
    repo: &Repo,
    number: u64,
    event: &str,
    head: &str,
    body: &str,
    inline: &[Inline],
) -> Result<String, String> {
    let path = format!("repos/{}/pulls/{number}/reviews", repo.repo);
    let mut payload = json!({"event": event});
    if !head.is_empty() {
        payload["commit_id"] = head.into();
    }
    if !inline.is_empty() {
        payload["comments"] = inline
            .iter()
            .map(|one| {
                let text = footer::add(&one.body, footer::INLINE);
                json!({"path": one.path, "line": one.line, "body": text})
            })
            .collect();
    }
    if !body.is_empty() {
        payload["body"] = footer::add(body, footer::SHORT).into();
    }
    let args: Vec<String> = ["api", &path, "--jq", ".id", "--input", "-"]
        .map(String::from)
        .into();
    Gh::find()?
        .call_with_input(&repo.host, &args, LIMIT, &payload.to_string())
        .map(|reply| reply.out.trim().to_string())
        .map_err(say)
}

/// The body of a review of ours, replaced.
pub fn edit(repo: &Repo, number: u64, id: &str, body: &str) -> Result<(), String> {
    let path = format!("repos/{}/pulls/{number}/reviews/{id}", repo.repo);
    let body = field("body", &footer::add(body, footer::SHORT));
    call(repo, &["api", &path, "-X", "PUT", "-f", &body]).map(|_| ())
}

/// What GitHub shows of a review of ours now.
#[derive(Debug, PartialEq, Eq)]
pub enum Standing {
    Active,
    Dismissed,
    Gone,
}

/// A refusal that says the review is not there (404).
fn says_gone(line: &str) -> bool {
    line.contains("404") || line.contains("Not Found")
}

/// A refusal that says the review is dismissed already: what was asked is done.
const ALREADY: &str = "dismissed pull request review";

/// The review as GitHub shows it: active, dismissed (by anyone) or gone.
pub fn standing(repo: &Repo, number: u64, id: &str) -> Result<Standing, String> {
    let path = format!("repos/{}/pulls/{number}/reviews/{id}", repo.repo);
    match call(repo, &["api", &path, "--jq", ".state"]) {
        Ok(state) if state.trim() == "DISMISSED" => Ok(Standing::Dismissed),
        Ok(_) => Ok(Standing::Active),
        Err(line) if says_gone(&line) => Ok(Standing::Gone),
        Err(line) => Err(line),
    }
}

/// Dismissed; a review dismissed already counts as done.
pub fn dismiss(repo: &Repo, number: u64, id: &str, message: &str) -> Result<(), String> {
    let path = format!("repos/{}/pulls/{number}/reviews/{id}/dismissals", repo.repo);
    let message = field("message", message);
    let done = call(
        repo,
        &[
            "api",
            &path,
            "-X",
            "PUT",
            "-f",
            "event=DISMISS",
            "-f",
            &message,
        ],
    );
    match done {
        Err(line) if line.contains(ALREADY) => Ok(()),
        other => other.map(|_| ()),
    }
}

/// A comment on the PR itself; its id.
pub fn note(repo: &Repo, number: u64, body: &str) -> Result<String, String> {
    let body = footer::add(body, footer::SHORT);
    Github::find()?.pr(repo, number).comment(&body).landed()
}

pub fn delete_comment(repo: &Repo, id: &str) -> Result<(), String> {
    let path = format!("repos/{}/issues/comments/{id}", repo.repo);
    call(repo, &["api", &path, "-X", "DELETE"]).map(|_| ())
}

const THREADS: &str = "query($owner: String!, $name: String!, $number: Int!) { repository(owner: $owner, name: $name) { pullRequest(number: $number) { reviewThreads(first: 100) { nodes { id isResolved isOutdated path line resolvedBy { login } comments(first: 50) { nodes { author { login } body } } } } } } }";
const RESOLVE: &str =
    "mutation($id: ID!) { resolveReviewThread(input: {threadId: $id}) { thread { id } } }";

pub fn threads(repo: &Repo, number: u64) -> Result<Vec<Thread>, String> {
    let (owner, name) = repo.repo.split_once('/').unwrap_or_default();
    let out = call(
        repo,
        &[
            "api",
            "graphql",
            "-f",
            &field("query", THREADS),
            "-f",
            &field("owner", owner),
            "-f",
            &field("name", name),
            "-F",
            &field("number", &number.to_string()),
        ],
    )?;
    let data: Value =
        serde_json::from_str(&out).map_err(|why| format!("GitHub's threads: {why}"))?;
    let nodes = data["data"]["repository"]["pullRequest"]["reviewThreads"]["nodes"].as_array();
    Ok(nodes
        .into_iter()
        .flatten()
        .map(|node| Thread {
            id: node["id"].as_str().unwrap_or_default().into(),
            resolved_by: node["isResolved"].as_bool().unwrap_or(false).then(|| {
                node["resolvedBy"]["login"]
                    .as_str()
                    .unwrap_or("someone")
                    .into()
            }),
            outdated: node["isOutdated"].as_bool().unwrap_or(false),
            place: format!(
                "{}:{}",
                node["path"].as_str().unwrap_or_default(),
                node["line"].as_u64().unwrap_or(0)
            ),
            comments: node["comments"]["nodes"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|comment| {
                    (
                        comment["author"]["login"]
                            .as_str()
                            .unwrap_or("someone")
                            .into(),
                        comment["body"]
                            .as_str()
                            .unwrap_or_default()
                            .lines()
                            .next()
                            .unwrap_or_default()
                            .into(),
                    )
                })
                .collect(),
        })
        .collect())
}

pub fn resolve(repo: &Repo, thread: &str) -> Result<(), String> {
    call(
        repo,
        &[
            "api",
            "graphql",
            "-f",
            &field("query", RESOLVE),
            "-f",
            &field("id", thread),
        ],
    )
    .map(|_| ())
}

/// Fold a review of ours away (GitHub's "outdated" fold), by its REST id.
pub fn hide(repo: &Repo, number: u64, review: &str) -> Result<(), String> {
    let path = format!("repos/{}/pulls/{number}/reviews/{review}", repo.repo);
    let node = call(repo, &["api", &path, "--jq", ".node_id"])?;
    prw_push::hide::minimize(repo, node.trim())
}

/// Every review of the PR as the REST list gives it (the first 100).
pub fn listed(repo: &Repo, number: u64) -> Result<Vec<Value>, String> {
    let path = format!("repos/{}/pulls/{number}/reviews?per_page=100", repo.repo);
    let out = call(repo, &["api", &path])?;
    serde_json::from_str(&out).map_err(|why| format!("GitHub's reviews: {why}"))
}

const NODES: &str = "query($owner: String!, $name: String!, $number: Int!) { repository(owner: $owner, name: $name) { pullRequest(number: $number) { reviews(last: 100) { nodes { id databaseId state isMinimized body author { login } } } comments(last: 100) { nodes { id databaseId isMinimized body author { login } } } } } }";

/// The last 100 reviews and comments of the PR as GraphQL gives them: `{"reviews": {"nodes"}, "comments": {"nodes"}}`.
pub fn nodes(repo: &Repo, number: u64) -> Result<Value, String> {
    let (owner, name) = repo.repo.split_once('/').unwrap_or_default();
    let out = call(
        repo,
        &[
            "api",
            "graphql",
            "-f",
            &field("query", NODES),
            "-f",
            &field("owner", owner),
            "-f",
            &field("name", name),
            "-F",
            &field("number", &number.to_string()),
        ],
    )?;
    let data: Value =
        serde_json::from_str(&out).map_err(|why| format!("GitHub's reviews: {why}"))?;
    Ok(data["data"]["repository"]["pullRequest"].clone())
}

/// How the head `to` stands to the head `from`, GitHub's word for it: "ahead" (only commits added), "identical",
/// "diverged" (a rebase or a rewrite) or "behind".
pub fn compare(repo: &Repo, from: &str, to: &str) -> Result<String, String> {
    let path = format!("repos/{}/compare/{from}...{to}?per_page=1", repo.repo);
    call(repo, &["api", &path, "--jq", ".status"]).map(|status| status.trim().to_string())
}
