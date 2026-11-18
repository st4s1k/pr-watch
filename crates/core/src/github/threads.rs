//! A PR's review threads on GitHub: listed, and resolved.
use serde_json::Value;

/// One thread of the PR, as the review lists it.
pub struct Thread {
    pub id: String,
    pub resolved_by: Option<String>,
    pub outdated: bool,
    pub place: String,
    /// The first comment's link, "" when it has none.
    pub link: String,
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

    /// Whether the line links at least one `#discussion_r<digits>` anchor and every anchor names a resolved thread.
    /// An anchor with no thread counts as not resolved.
    pub fn all_resolved(threads: &[Thread], line: &str) -> bool {
        let anchors = Self::anchors(line);
        !anchors.is_empty()
            && anchors.iter().all(|anchor| {
                threads.iter().any(|thread| {
                    thread.resolved_by.is_some() && thread.link.ends_with(&format!("#{anchor}"))
                })
            })
    }

    /// Each `discussion_r<digits>` anchor of the line, whole digits.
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

    /// Whether `me` began open threads and every one of them says Already there.
    pub fn only_existing(threads: &[Thread], me: &str) -> bool {
        Self::any_open(threads, me)
            && Self::open_of(threads, me).all(|body| body.starts_with(Self::EXISTING))
    }
}

pub(super) const THREADS: &str = "query($owner: String!, $name: String!, $number: Int!) { repository(owner: $owner, name: $name) { pullRequest(number: $number) { reviewThreads(first: 100) { nodes { id isResolved isOutdated path line resolvedBy { login } comments(first: 50) { nodes { author { login } body url } } } } } } }";
pub(super) const RESOLVE: &str =
    "mutation($id: ID!) { resolveReviewThread(input: {threadId: $id}) { thread { id } } }";

pub(super) const STARTER: &str = "query($id: ID!) { node(id: $id) { ... on PullRequestReviewThread { comments(first: 1) { nodes { author { login } } } } } }";

pub(super) fn thread(node: &Value) -> Thread {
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
        link: text(&node["comments"]["nodes"][0]["url"], ""),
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
