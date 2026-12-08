use prw_core::prreads::PrReads;
use prw_core::HostError as Failed;
use prw_pr::answer::Talk;
use prw_pr::conversation::Conversation;
use prw_pr::picture::Thread;
use prw_store::keep::Reply;
use prw_types::clock;
use prw_types::settings::Repo;
use serde_json::Value;

use crate::Error;

const GONE: &str = "it is no longer on GitHub";
const THERE: &str = "a reply of yours is there already";

type Said = Vec<(String, i64, bool)>;

fn ask(answer: Result<Value, Failed>) -> Result<Value, Error> {
    match answer {
        Ok(found) => Ok(found),
        Err(Failed::NoNode(_)) => Ok(Value::Null),
        Err(
            why @ (Failed::NoProgram
            | Failed::TimedOut
            | Failed::Gone(_)
            | Failed::NotModified(_)
            | Failed::Said(_)
            | Failed::Garbled { .. }
            | Failed::NotJson
            | Failed::Json { .. }),
        ) => Err(why.into()),
    }
}

fn line(reads: &dyn PrReads, repo: &Repo, id: &str) -> Result<Result<Said, &'static str>, Error> {
    let node = ask(reads.review_thread(repo, id))?;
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
            (
                by.to_string(),
                at,
                repo.me
                    .as_ref()
                    .is_some_and(|me| by.eq_ignore_ascii_case(me.as_str())),
            )
        })
        .collect()))
}

fn conversation(
    reads: &dyn PrReads,
    repo: &Repo,
    number: prw_types::PrNumber,
    thread: &Thread,
) -> Result<Result<Said, &'static str>, Error> {
    let again = match reads.pr_fields(repo, number, &Conversation::fields()) {
        Err(Failed::NoNode(_)) => return Ok(Err(GONE)),
        found => ask(found)?,
    };
    let talk = Talk::read(&again).map_err(|why| Failed::Json {
        step: "the PR's comments are not read",
        why,
    })?;
    let says = Conversation::of(
        &talk,
        &[],
        repo.me.as_ref().map_or("", prw_types::GitLogin::as_str),
    )
    .threads();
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

pub enum Refusal {
    Drop(String),
    Hold(String),
}

pub fn refusal(
    reads: &dyn PrReads,
    repo: &Repo,
    number: prw_types::PrNumber,
    reply: &Reply,
    thread: Option<&Thread>,
) -> Result<Option<Refusal>, Error> {
    let now = match thread.filter(|thread| !thread.kind.is_empty()) {
        Some(thread) => conversation(reads, repo, number, thread)?,
        None => line(reads, repo, &reply.thread)?,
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
