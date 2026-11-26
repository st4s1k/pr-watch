use serde::de::Error as _;
use serde::Deserialize;

use super::reviews::Login;
use crate::GithubError as Error;

#[derive(Debug, PartialEq, Eq)]
pub struct Thread {
    pub id: String,
    pub resolved_by: Option<String>,
    pub outdated: bool,
    pub place: String,
    pub link: String,
    pub comments: Vec<(String, String)>,
}

impl Thread {
    pub const EXISTING: &str = "Already there: ";

    fn open_of<'a>(threads: &'a [Thread], me: &'a str) -> impl Iterator<Item = &'a str> {
        threads
            .iter()
            .filter(|thread| thread.resolved_by.is_none())
            .filter_map(|thread| thread.comments.first())
            .filter(move |(author, _)| author == me)
            .map(|(_, body)| body.as_str())
    }

    pub fn any_open(threads: &[Thread], me: &str) -> bool {
        Self::open_of(threads, me).next().is_some()
    }

    pub fn all_resolved(threads: &[Thread], line: &str) -> bool {
        let anchors = Self::anchors(line);
        !anchors.is_empty()
            && anchors.iter().all(|anchor| {
                threads.iter().any(|thread| {
                    thread.resolved_by.is_some() && thread.link.ends_with(&format!("#{anchor}"))
                })
            })
    }

    fn anchors(line: &str) -> Vec<String> {
        const MARK: &str = "#discussion_r";
        line.split(MARK)
            .skip(1)
            .filter_map(|rest| {
                let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
                (!digits.is_empty()).then(|| format!("discussion_r{digits}"))
            })
            .collect()
    }

    pub(super) fn list(out: &str) -> Result<Vec<Thread>, Error> {
        serde_json::from_str::<Answer>(out)
            .and_then(Answer::threads)
            .map_err(|why| Error::Garbled {
                what: "GitHub's threads".into(),
                why,
            })
    }

    pub fn only_existing(threads: &[Thread], me: &str) -> bool {
        Self::any_open(threads, me)
            && Self::open_of(threads, me).all(|body| body.starts_with(Self::EXISTING))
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
struct Page<T> {
    total_count: u64,
    nodes: Vec<T>,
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

impl<T> Page<T> {
    fn whole(self, first: u64) -> Result<Vec<T>, serde_json::Error> {
        if self.nodes.len() as u64 != self.total_count.min(first) {
            return Err(serde_json::Error::custom(format!(
                "{} of {} nodes",
                self.nodes.len(),
                self.total_count
            )));
        }
        Ok(self.nodes)
    }
}

impl Node {
    fn thread(self) -> Result<Thread, serde_json::Error> {
        let name = |login: Option<Login>| login.map_or_else(|| "someone".into(), |one| one.login);
        let comments = self.comments.whole(50)?;
        Ok(Thread {
            id: self.id,
            resolved_by: self.is_resolved.then(|| name(self.resolved_by)),
            outdated: self.is_outdated,
            place: format!("{}:{}", self.path, self.line.unwrap_or(0)),
            link: comments
                .first()
                .map(|first| first.url.clone())
                .unwrap_or_default(),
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
