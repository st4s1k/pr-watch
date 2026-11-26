use serde_json::Value;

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
