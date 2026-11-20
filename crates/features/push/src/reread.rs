//! A thread read again from GitHub just before a reply goes to it: the check's read may be minutes old, and your
//! session replies on GitHub by its own rules. Nothing is posted when the thread is gone or resolved, when a reply of
//! yours is there already, or when a teammate commented after the session wrote the reply (it waits for a new word).
use prw_core::clock;
use prw_core::github::Github;
use prw_core::keep::Reply;
use prw_core::settings::Repo;
use prw_core::GithubError as Failed;
use prw_pr::conversation::Conversation;
use prw_pr::picture::Thread;
use serde_json::Value;

use crate::Error;

const LINE: &str = "query($thread: ID!) { node(id: $thread) { __typename ... on PullRequestReviewThread { isResolved \
    comments(last: 50) { nodes { createdAt author { login } } } } } }";
const GONE: &str = "it is no longer on GitHub";
const THERE: &str = "a reply of yours is there already";

/// What a thread has now: (who, when, yours) of each comment, oldest first.
type Said = Vec<(String, i64, bool)>;

fn ask(github: &Github, repo: &Repo, args: &[&str]) -> Result<Value, Error> {
    match github.read(repo, args) {
        Ok(out) => serde_json::from_str(&out).map_err(Error::NoJson),
        Err(Failed::NoNode(_)) => Ok(Value::Null),
        Err(
            why @ (Failed::NoGh
            | Failed::GhTimedOut
            | Failed::Gone(_)
            | Failed::NotModified(_)
            | Failed::Gh(_)
            | Failed::Garbled { .. }
            | Failed::NotJson
            | Failed::Json { .. }),
        ) => Err(why.into()),
    }
}

fn line(github: &Github, repo: &Repo, id: &str) -> Result<Result<Said, &'static str>, Error> {
    let answer = ask(
        github,
        repo,
        &[
            "api",
            "graphql",
            "-f",
            &format!("query={LINE}"),
            "-f",
            &format!("thread={id}"),
        ],
    )?;
    let node = &answer["data"]["node"];
    if node.is_null() {
        return Ok(Err(GONE));
    }
    if node["isResolved"] == true {
        return Ok(Err("it is resolved on GitHub"));
    }
    let comments = node["comments"]["nodes"]
        .as_array()
        .map_or(&[][..], Vec::as_slice);
    Ok(Ok(comments
        .iter()
        .map(|c| {
            let by = c["author"]["login"].as_str().unwrap_or("");
            let at = c["createdAt"].as_str().and_then(clock::parse).unwrap_or(0);
            (by.to_string(), at, by.eq_ignore_ascii_case(&repo.me))
        })
        .collect()))
}

/// The PR's conversation as the card reads it: the say `thread` and every say of a teammate; `Err` when it is gone,
/// or a reply of yours names it already.
fn conversation(
    github: &Github,
    repo: &Repo,
    number: u64,
    thread: &Thread,
) -> Result<Result<Said, &'static str>, Error> {
    let query = format!(
        "query($owner: String!, $name: String!) {{ repository(owner: $owner, name: $name) {{ \
         again: pullRequest(number: {number}) {{ {} }} }} }}",
        Conversation::fields()
    );
    let (owner, name) = repo.repo.split_once('/').unwrap_or((&repo.repo, ""));
    let answer = ask(
        github,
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
        ],
    )?;
    let says = Conversation::of(&answer["data"]["repository"]["again"], &repo.me).threads();
    let Some(this) = says.iter().find(|say| say.id == thread.id) else {
        return Ok(Err(GONE));
    };
    if this.answered {
        return Ok(Err(THERE));
    }
    Ok(Ok(says
        .iter()
        .map(|say| (say.by.clone(), clock::parse(&say.at).unwrap_or(0), false))
        .collect()))
}

/// Why nothing is to be posted: the reply is no longer wanted (`Drop`), or it waits for a new word (`Hold`).
pub enum Refusal {
    Drop(String),
    Hold(String),
}

/// Why nothing is to be posted on the reply's thread as GitHub has it now, or None. Err: GitHub was not read.
pub fn refusal(
    github: &Github,
    repo: &Repo,
    number: u64,
    reply: &Reply,
    thread: Option<&Thread>,
) -> Result<Option<Refusal>, Error> {
    let now = match thread.filter(|thread| !thread.kind.is_empty()) {
        Some(thread) => conversation(github, repo, number, thread)?,
        None => line(github, repo, &reply.thread)?,
    };
    let said = match now {
        Ok(said) => said,
        Err(why) => return Ok(Some(Refusal::Drop(why.into()))),
    };
    if said.last().is_some_and(|(.., mine)| *mine)
        || said.iter().any(|(_, at, mine)| *mine && *at > reply.at)
    {
        return Ok(Some(Refusal::Drop(THERE.into())));
    }
    Ok(said
        .iter()
        .rev()
        .find(|(_, at, mine)| !mine && *at > reply.at)
        .map(|(by, ..)| {
            Refusal::Hold(format!(
                "{by} commented after your session's word, so it waits for a new one"
            ))
        }))
}
