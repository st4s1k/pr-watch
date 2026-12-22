use prw_core::githost::GitHost;
use prw_core::githost::ThreadTalk;
use prw_core::HostError as Failed;
use prw_pr::conversation::Conversation;
use prw_pr::picture::Thread;
use prw_store::keep::{Reply, Say};
use prw_types::clock;
use prw_types::settings::Repo;

use crate::Error;

const GONE: &str = "it is no longer on GitHub";
const THERE: &str = "a reply of yours is there already";

type Said = Vec<(String, i64, bool)>;

enum Unsaid {
    Gone(&'static str),
    There,
}

fn holds_marker<'a>(mut bodies: impl Iterator<Item = &'a str>, id: i64) -> bool {
    let marker = Say::marker(id);
    bodies.any(|body| body.lines().any(|line| line.trim() == marker))
}

fn ask(answer: Result<Option<ThreadTalk>, Failed>) -> Result<Option<ThreadTalk>, Error> {
    match answer {
        Ok(found) => Ok(found),
        Err(Failed::NoNode(_)) => Ok(None),
        Err(
            why @ (Failed::NoProgram
            | Failed::LoginUnknown
            | Failed::TimedOut
            | Failed::Halted(_)
            | Failed::Unreached { .. }
            | Failed::Gone(_)
            | Failed::NotModified(_)
            | Failed::Said(_)
            | Failed::Garbled { .. }
            | Failed::NotJson
            | Failed::Json { .. }),
        ) => Err(why.into()),
    }
}

fn line(reads: &dyn GitHost, repo: &Repo, reply: &Reply) -> Result<Result<Said, Unsaid>, Error> {
    let Some(talk) = ask(reads.thread_talk(repo, &reply.thread))? else {
        return Ok(Err(Unsaid::Gone(GONE)));
    };
    if holds_marker(talk.bodies.iter().map(String::as_str), reply.id) {
        return Ok(Err(Unsaid::There));
    }
    if talk.resolved {
        return Ok(Err(Unsaid::Gone("it is resolved on GitHub")));
    }
    Ok(Ok(talk
        .said
        .into_iter()
        .map(|(by, at)| {
            let mine = repo
                .me
                .as_ref()
                .is_some_and(|me| by.eq_ignore_ascii_case(me.as_str()));
            (by, at, mine)
        })
        .collect()))
}

fn conversation(
    reads: &dyn GitHost,
    repo: &Repo,
    number: prw_types::PrNumber,
    thread: &Thread,
    reply: &Reply,
) -> Result<Result<Said, Unsaid>, Error> {
    let talk = match reads.talk(repo, number) {
        Err(Failed::NoNode(_)) => return Ok(Err(Unsaid::Gone(GONE))),
        found => found?,
    };
    let bodies = talk.comments.nodes.iter().map(|c| c.body.as_str());
    if holds_marker(bodies, reply.id) {
        return Ok(Err(Unsaid::There));
    }
    let says = Conversation::of(
        &talk,
        &[],
        repo.me.as_ref().map_or("", prw_types::GitLogin::as_str),
    )
    .threads();
    let Some(this) = says.iter().find(|say| say.id == thread.id) else {
        return Ok(Err(Unsaid::Gone(GONE)));
    };
    if this.answered {
        return Ok(Err(Unsaid::Gone(THERE)));
    }
    Ok(Ok(vec![(
        this.by.clone(),
        clock::parse(&this.at).unwrap_or(0),
        false,
    )]))
}

pub enum Refusal {
    Drop(String),
    Hold(String),
    There,
}

pub fn refusal(
    reads: &dyn GitHost,
    repo: &Repo,
    number: prw_types::PrNumber,
    reply: &Reply,
    thread: Option<&Thread>,
) -> Result<Option<Refusal>, Error> {
    let now = match thread.filter(|thread| !thread.kind.is_empty()) {
        Some(thread) => conversation(reads, repo, number, thread, reply)?,
        None => line(reads, repo, reply)?,
    };
    let said = match now {
        Ok(said) => said,
        Err(Unsaid::Gone(why)) => return Ok(Some(Refusal::Drop(why.into()))),
        Err(Unsaid::There) => return Ok(Some(Refusal::There)),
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

#[cfg(test)]
#[path = "tests/reread.rs"]
mod tests;
