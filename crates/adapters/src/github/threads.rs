use serde::Deserialize;

use super::reviews::Login;
use prw_core::githost::Page;
use prw_core::githost::Thread;
use prw_core::HostError as Error;
use prw_types::gitlogin::GitLogin;

pub(super) struct ThreadAnswer;

impl ThreadAnswer {
    pub(super) fn list(out: &str) -> Result<Vec<Thread>, Error> {
        serde_json::from_str::<Answer>(out)
            .and_then(Answer::threads)
            .map_err(|why| Error::Garbled {
                what: "GitHub's threads".into(),
                why,
            })
    }
}

pub(super) const THREADS: &str = "query($owner: String!, $name: String!, $number: Int!) { repository(owner: $owner, name: $name) { pullRequest(number: $number) { reviewThreads(first: 100) { totalCount nodes { id isResolved isOutdated path line resolvedBy { login } comments(first: 50) { totalCount nodes { author { login } body url } } } } } } }";
pub(super) const RESOLVE: &str =
    "mutation($id: ID!) { resolveReviewThread(input: {threadId: $id}) { thread { id } } }";

pub(super) const STARTER: &str = "query($id: ID!) { node(id: $id) { ... on PullRequestReviewThread { comments(first: 1) { nodes { author { login } } } } } }";

#[derive(Deserialize)]
struct Answer {
    data: Data,
}

#[derive(Deserialize)]
struct Data {
    repository: Repository,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Repository {
    pull_request: PullRequest,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PullRequest {
    review_threads: Page<Node>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Node {
    id: String,
    is_resolved: bool,
    is_outdated: bool,
    path: String,
    #[serde(deserialize_with = "Option::deserialize")]
    line: Option<u64>,
    #[serde(deserialize_with = "Option::deserialize")]
    resolved_by: Option<Login>,
    comments: Page<Comment>,
}

#[derive(Deserialize)]
struct Comment {
    #[serde(deserialize_with = "Option::deserialize")]
    author: Option<Login>,
    body: String,
    url: String,
}

impl Answer {
    fn threads(self) -> Result<Vec<Thread>, serde_json::Error> {
        self.data
            .repository
            .pull_request
            .review_threads
            .whole(100)?
            .into_iter()
            .map(Node::thread)
            .collect()
    }
}

impl Node {
    fn thread(self) -> Result<Thread, serde_json::Error> {
        let name = |login: Option<Login>| {
            login.map_or_else(|| "someone".into(), |one| one.login.to_string())
        };
        let comments = self.comments.whole(50)?;
        Ok(Thread {
            id: self.id,
            resolved_by: self.is_resolved.then(|| {
                self.resolved_by
                    .map_or_else(GitLogin::someone, |one| one.login)
            }),
            outdated: self.is_outdated,
            place: format!("{}:{}", self.path, self.line.unwrap_or(0)),
            link: comments
                .first()
                .map(|first| first.url.clone())
                .unwrap_or_default(),
            urls: comments.iter().map(|comment| comment.url.clone()).collect(),
            comments: comments
                .into_iter()
                .map(|comment| {
                    let first = comment.body.lines().next().unwrap_or_default().into();
                    (name(comment.author), first)
                })
                .collect(),
        })
    }
}

#[cfg(test)]
#[path = "tests/threads.rs"]
mod tests;
