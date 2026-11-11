//! A PR's review threads on GitHub: listed, and resolved.
use serde_json::Value;

use super::{Github, GithubPr, Wrote};
use crate::settings::Repo;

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
    /// What a comment on a line the PR did not change starts with.
    pub const EXISTING: &str = "Already there: ";

    /// The first comment of each open thread that `me` began.
    fn open_of<'a>(threads: &'a [Thread], me: &'a str) -> impl Iterator<Item = &'a str> {
        threads
            .iter()
            .filter(|thread| thread.resolved_by.is_none())
            .filter_map(|thread| thread.comments.first())
            .filter(move |(author, _)| author == me)
            .map(|(_, body)| body.as_str())
    }

    /// Whether a thread that `me` began is still open.
    pub fn any_open(threads: &[Thread], me: &str) -> bool {
        Self::open_of(threads, me).next().is_some()
    }

    /// Whether `me` began open threads and every one of them says Already there.
    pub fn only_existing(threads: &[Thread], me: &str) -> bool {
        Self::any_open(threads, me)
            && Self::open_of(threads, me).all(|body| body.starts_with(Self::EXISTING))
    }
}

const THREADS: &str = "query($owner: String!, $name: String!, $number: Int!) { repository(owner: $owner, name: $name) { pullRequest(number: $number) { reviewThreads(first: 100) { nodes { id isResolved isOutdated path line resolvedBy { login } comments(first: 50) { nodes { author { login } body } } } } } } }";
const RESOLVE: &str =
    "mutation($id: ID!) { resolveReviewThread(input: {threadId: $id}) { thread { id } } }";

impl GithubPr<'_> {
    pub fn threads(&self) -> Result<Vec<Thread>, String> {
        let out = self.github.graphql(self.repo, THREADS, self.number)?;
        let data: Value =
            serde_json::from_str(&out).map_err(|why| format!("GitHub's threads: {why}"))?;
        let nodes = data["data"]["repository"]["pullRequest"]["reviewThreads"]["nodes"].as_array();
        Ok(nodes.into_iter().flatten().map(thread).collect())
    }
}

impl Github {
    /// The thread (its node id) marked resolved.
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
}

fn thread(node: &Value) -> Thread {
    let text = |value: &Value, default: &'static str| value.as_str().unwrap_or(default).to_string();
    Thread {
        id: text(&node["id"], ""),
        resolved_by: node["isResolved"]
            .as_bool()
            .unwrap_or(false)
            .then(|| text(&node["resolvedBy"]["login"], "someone")),
        outdated: node["isOutdated"].as_bool().unwrap_or(false),
        place: format!(
            "{}:{}",
            text(&node["path"], ""),
            node["line"].as_u64().unwrap_or(0)
        ),
        comments: node["comments"]["nodes"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|comment| {
                let body = text(&comment["body"], "");
                (
                    text(&comment["author"]["login"], "someone"),
                    body.lines().next().unwrap_or_default().into(),
                )
            })
            .collect(),
    }
}
