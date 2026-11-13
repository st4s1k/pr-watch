//! What a ticket's own session says about it, as `prw step | ask | unask | question | decided | repo | ticket-needed`
//! (skills-prw/prw-pr-implement). Each is a move of a table or a kept note; a step, a question or a repo that is not one gets
//! one line saying why and nothing is kept.
use crate::Error;
use prw_core::config::Settings;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::story::Story;
use prw_core::table::{Registry, Who};
use prw_core::{clock, keep};
use prw_pr::engine::QUESTIONS;
use serde_json::{json, Value};

use crate::event::StepEvent;
use crate::question::{Question, QuestionEvent};
use crate::ticket::Ticket;
use crate::work::Work;
use crate::{asks, claims, firstpr, mirror, plan, prs, unsent};

/// A step word: the event it is on the step table, and the state it reaches.
const STEPS: [(&str, StepEvent, &str); 7] = [
    ("read", StepEvent::Read, "read"),
    ("plan", StepEvent::Plan, "plan"),
    ("planned", StepEvent::Written, "plan_ready"),
    ("build", StepEvent::BuildIt, "build"),
    ("test", StepEvent::Test, "test"),
    ("pr", StepEvent::PrOpened, "pr"),
    ("done", StepEvent::Delivered, "done"),
];
const ASKED: &str = "ticket-ask";
/// The session's reply to your answer, kept while the question it opened again is open.
pub(crate) const REPLY: &str = "ticket-reply";
/// The most characters of a reply: a line, not a report.
const LONGEST_REPLY: usize = 2000;

fn by(session: &str) -> Who<'_> {
    Who::Session(if session.is_empty() { "cli" } else { session })
}

pub(crate) fn note(conn: &Connection, kind: &str, key: &str) -> Option<String> {
    keep::note_get(conn, kind, key).ok().flatten()
}

fn put(conn: &mut Connection, kind: &str, key: &str, value: &str) -> Result<(), Error> {
    keep::note_put(conn, kind, key, value).map_err(Error::from)
}

/// `prw step <KEY> <word>`: the ticket's step as its session reports it. The step it is on already says nothing new.
/// `pr` is the word `prw pr-staged` says for the session, once the PR exists: none open, it is refused. `done` on a ticket
/// whose plan says `By hand:` makes it your own task too.
pub fn step(
    reg: &Registry,
    state_dir: &StateDir,
    conn: &mut Connection,
    session: &str,
    (key, word): (&str, &str),
    now: i64,
) -> Result<String, Error> {
    if word == "pr" && Ticket::of(conn, key).kept_state() != Some("pr") {
        let repo = Work::of(conn, key)
            .map(|here| here.repo)
            .unwrap_or_default();
        if firstpr::open_one(conn, key, &repo).is_none() {
            return Err(Error::Refused(format!(
                "{key}: no PR is open; `prw pr-staged` opens it and moves the step"
            )));
        }
    }
    let line = reached(reg, conn, session, (key, word), now)?;
    // a ticket with a part by hand is your own task once its delivery is done
    let hand = (word == "done")
        .then(|| plan::of(state_dir, key).hand)
        .flatten();
    let Some(what) = hand else {
        return Ok(line);
    };
    let by = if session.is_empty() { "cli" } else { session };
    let own = claims::own(state_dir, reg, conn, (key, by, &what), now)
        .unwrap_or_else(|refused| refused.to_string());
    Ok(format!("{line}\n{own}"))
}

/// The step a word reaches, with no look for a PR: `prw pr-staged` has just opened it.
pub(crate) fn reached(
    reg: &Registry,
    conn: &mut Connection,
    session: &str,
    (key, word): (&str, &str),
    now: i64,
) -> Result<String, Error> {
    let (_, event, target) = STEPS
        .iter()
        .find(|(name, ..)| *name == word)
        .ok_or_else(|| {
            let names: Vec<&str> = STEPS.iter().map(|(name, ..)| *name).collect();
            Error::Refused(format!("{word} is not a step: {}", names.join(", ")))
        })?;
    let ticket = Ticket::of(conn, key);
    let at = ticket.kept_state().map(String::from);
    if at.as_deref() == Some(target) {
        return Ok(format!("{key}: step {word}"));
    }
    let why = format!("its session reports {word}");
    ticket
        .advance((conn, reg), (*event, &why), by(session), now)
        .map_err(|why| match at.as_deref() {
            // the door's refusal is a plain line (`Error::Stored`), so its words are all there is to read
            Some(from) if !why.to_string().contains("is in ") => Error::Refused(format!(
                "{key} is in {from}: {word} is not a step from there ({why})"
            )),
            _ => why,
        })?;
    match word {
        "planned" => {
            let repo =
                Work::of(conn, key).map_or_else(String::new, |work| format!("Repo: {}", work.repo));
            mirror::show(
                conn,
                key,
                ("plan", &repo),
                "session",
                json!({"label": format!("The plan · {key}")}),
                now,
            );
        }
        "pr" => mirror::show(
            conn,
            key,
            ("pr-ready", &format!("{key}: the PR is open")),
            "session",
            json!({}),
            now,
        ),
        _ => {}
    }
    Ok(format!("{key}: step {word}"))
}

/// One move of the ticket's question through the door.
fn advance_question(
    reg: &Registry,
    conn: &mut Connection,
    key: &str,
    (event, who): (QuestionEvent, Who),
    now: i64,
) -> Result<(), Error> {
    Question::of(conn, key)
        .advance(event, who)
        .why("its session asks")
        .send(conn, reg, now)
        .map(|_| ())
        .map_err(Error::from)
}

/// The question a ticket's session has open, if one is.
pub fn asked(conn: &Connection, key: &str) -> Option<String> {
    let open = Question::of(conn, key).state() == Some(Question::Asked);
    open.then(|| note(conn, ASKED, key)).flatten()
}

/// `prw ask <KEY> "<question>"`: one question for you, or a round (`questions`, round.rs: `text` holds them as one
/// line); the session then waits for the answer.
pub fn ask(
    reg: &Registry,
    conn: &mut Connection,
    session: &str,
    (key, text, questions): (&str, &str, &[Value]),
    now: i64,
) -> Result<String, Error> {
    if text.trim().is_empty() {
        return Err(Error::Usage("usage: prw ask <KEY> \"<question>\""));
    }
    if asked(conn, key).is_some() {
        return Err(Error::Refused(format!(
            "{key} has a question open: take it back with `prw unask` first"
        )));
    }
    advance_question(reg, conn, key, (QuestionEvent::Ask, by(session)), now)?;
    put(conn, ASKED, key, text.trim())?;
    keep::note_del(conn, REPLY, key)?;
    crate::round::keep_round(conn, key, (text.trim(), questions))?;
    mirror::show(conn, key, ("ask", text.trim()), "session", json!({}), now);
    Ok(format!(
        "{key}: asked; wait for the answer, PR Watch brings it"
    ))
}

/// `prw ask <KEY> --again "<reply>"`: your answer was a question; the session replies and your question opens again, as it
/// was. Only right after your answer: a step or a new ask since ends it.
pub fn ask_again(
    reg: &Registry,
    conn: &mut Connection,
    session: &str,
    key: &str,
    reply: &str,
    now: i64,
) -> Result<String, Error> {
    let reply = reply.trim();
    if reply.is_empty() {
        return Err(Error::Usage("usage: prw ask <KEY> --again \"<reply>\""));
    }
    if reply.chars().count() > LONGEST_REPLY {
        return Err(Error::Refused(format!(
            "a reply is 1 to {LONGEST_REPLY} characters"
        )));
    }
    if asked(conn, key).is_some() {
        return Err(Error::Refused(format!(
            "{key} has a question open: your user has not answered it yet"
        )));
    }
    if Question::of(conn, key).state().is_none() {
        return Err(Error::Refused(format!(
            "{key} never asked: `--again` reopens a question your user answered"
        )));
    }
    if !Question::answered_last(conn, key) {
        return Err(Error::Refused(format!(
            "{key}: a step or a new ask came after the answer: ask with `prw ask`"
        )));
    }
    advance_question(reg, conn, key, (QuestionEvent::Ask, by(session)), now)?;
    put(conn, REPLY, key, reply)?;
    mirror::show(conn, key, ("say", reply), "session", json!({}), now);
    Ok(format!(
        "{key}: answered and asked again; wait for the answer, PR Watch brings it"
    ))
}

/// `prw unask <KEY> "<why>"`: the session takes its open question back, answered elsewhere.
pub fn unask(
    reg: &Registry,
    conn: &mut Connection,
    session: &str,
    (key, why): (&str, &str),
    now: i64,
) -> Result<String, Error> {
    if why.trim().is_empty() {
        return Err(Error::Usage("usage: prw unask <KEY> \"<why>\""));
    }
    if asked(conn, key).is_none() {
        return Err(Error::Refused(format!("{key} has no open question")));
    }
    advance_question(reg, conn, key, (QuestionEvent::Answer, by(session)), now)?;
    keep::note_del(conn, REPLY, key)?;
    mirror::show(
        conn,
        key,
        (
            "status",
            &format!("It took back its question: {}", why.trim()),
        ),
        "app",
        json!({}),
        now,
    );
    Ok(format!("{key}: question taken back"))
}

/// Your answer arrived: the question is answered, as you.
pub fn answered(reg: &Registry, conn: &mut Connection, key: &str, now: i64) -> Result<(), Error> {
    advance_question(reg, conn, key, (QuestionEvent::Answer, Who::You), now)?;
    keep::note_del(conn, REPLY, key)?;
    unsent::clear(conn, key)
}

/// The questions for someone else of `key`, each {id, for, blocks, parts, pr, asked, decided}.
pub fn questions(conn: &Connection, key: &str) -> Vec<Value> {
    note(conn, QUESTIONS, key)
        .and_then(|text| serde_json::from_str::<Vec<Value>>(&text).ok())
        .unwrap_or_default()
}

/// Keep the questions of `key` as given.
pub fn keep_questions(conn: &mut Connection, key: &str, all: &[Value]) -> Result<(), Error> {
    put(
        conn,
        QUESTIONS,
        key,
        &Value::Array(all.to_vec()).to_string(),
    )
}

/// What a question stops, as the person wrote it: "" for nothing ("none", "nothing" or no words).
fn blocks_text(blocks: &str) -> &str {
    let text = blocks.trim();
    if matches!(text.to_lowercase().as_str(), "" | "none" | "nothing") {
        ""
    } else {
        text
    }
}

/// What the kept question `one` stops: "" when it stops nothing and is built as the ticket says.
pub(crate) fn blocks_of(one: &Value) -> &str {
    blocks_text(one["blocks"].as_str().unwrap_or(""))
}

/// Keep a question for `role` on `key`, its id returned. `pr`: the PR it is about; `decision`: the decision of the
/// story a private review found the architecture against (its answer settles that one).
pub(crate) fn add_question(
    conn: &mut Connection,
    key: &str,
    (role, blocks, parts): (&str, &str, &Value),
    (pr, decision): (Option<&str>, Option<&str>),
    now: i64,
) -> Result<String, Error> {
    let mut all = questions(conn, key);
    let id = format!("q{}", all.len() + 1);
    let mut one = json!({"id": id, "for": role, "blocks": blocks_text(blocks), "parts": parts, "pr": pr,
        "asked": clock::stamp(now), "decided": null});
    if let Some(decision) = decision {
        one["decision"] = json!(decision);
    }
    all.push(one);
    put(conn, QUESTIONS, key, &Value::Array(all).to_string())?;
    Ok(id)
}

/// `prw question <KEY> --for <role> --blocks <what|none> --file <json> [--pr <repo>#<n>]`: a question for someone
/// else, in parts; the session goes on with what it does not block.
pub fn question(
    conn: &mut Connection,
    key: &str,
    given: &[(&str, Option<&str>)],
    now: i64,
) -> Result<String, Error> {
    let flag = |name: &str| {
        given
            .iter()
            .find_map(|(flag, value)| (*flag == name).then_some(*value).flatten())
    };
    let (Some(role), Some(blocks), Some(file)) = (flag("--for"), flag("--blocks"), flag("--file"))
    else {
        return Err(Error::Usage("usage: prw question <KEY> --for <role> --blocks <what|none> --file <json> [--pr <repo>#<PR>]"));
    };
    let parts: Value = std::fs::read_to_string(file)
        .map_err(|why| Error::Refused(format!("{file} cannot be read: {why}")))
        .and_then(|text| {
            serde_json::from_str(&text)
                .map_err(|why| Error::Refused(format!("{file} is not JSON: {why}")))
        })?;
    let id = add_question(conn, key, (role, blocks, &parts), (flag("--pr"), None), now)?;
    let blocking = match blocks_text(blocks) {
        "" => "it blocks nothing".to_string(),
        text => format!("it blocks {text}"),
    };
    Ok(format!(
        "{key}: question {id} for {role} kept; {blocking}: go on with the rest"
    ))
}

/// `prw decided <KEY> <id> "<what it read>"`: the answer to that question read, in one line.
pub fn decided(
    conn: &mut Connection,
    (key, id, read): (&str, &str, &str),
) -> Result<String, Error> {
    let mut all = questions(conn, key);
    let one = all
        .iter_mut()
        .find(|one| one["id"] == id)
        .ok_or_else(|| Error::NoQuestion {
            key: key.to_string(),
            id: id.to_string(),
        })?;
    one["decided"] = json!(read);
    put(conn, QUESTIONS, key, &Value::Array(all).to_string())?;
    Ok(format!("{key}: kept what you read of {id}"))
}

/// `prw ticket-needed <KEY> --what <line> --why <line>`: a new ticket is needed; it shows on the story's row and in the
/// Ticket chat. The same ask said again counts one more.
pub fn ticket_needed(
    conn: &mut Connection,
    session: &str,
    key: &str,
    (what, why): (&str, &str),
    now: i64,
) -> Result<String, Error> {
    const USAGE: &str = "usage: prw ticket-needed <KEY> --what \"<one line>\" --why \"<one line>\"";
    if !valid_key(key) || what.trim().is_empty() || why.trim().is_empty() {
        return Err(Error::Usage(USAGE));
    }
    let story = Story::of(conn, key).key;
    let (found, again) = asks::ask(conn, (key, &story), (what, why), session, now)
        .map_err(|wrong| Error::Refused(format!("{wrong}\n{USAGE}")))?;
    let id = found["id"].as_str().unwrap_or("");
    if !again {
        let text = format!(
            "What: {}\nWhy: {}",
            found["what"].as_str().unwrap_or(""),
            found["why"].as_str().unwrap_or("")
        );
        mirror::show(
            conn,
            key,
            ("ticket-needed", &text),
            "session",
            json!({"label": "A ticket is needed", "id": id}),
            now,
        );
    }
    Ok(format!("{key}: a ticket is needed; it shows on My tickets. Go on with your own work: PR Watch tells you its key once it is created. Its id is {id}.{}", if again { " (asked again)" } else { "" }))
}

/// `prw ticket-needed-done <KEY> <id> --why <line>`: the story's own session takes its ask back, because the work went
/// into a PR of its own ticket. The ask leaves My tickets at once. An ask of another story is refused and stays.
pub fn ticket_needed_done(
    conn: &mut Connection,
    (session, key, id): (&str, &str, &str),
    why: &str,
    now: i64,
) -> Result<String, Error> {
    const USAGE: &str = "usage: prw ticket-needed-done <KEY> <id> --why \"<one line>\"";
    if !valid_key(key) || id.is_empty() || why.trim().is_empty() {
        return Err(Error::Usage(USAGE));
    }
    let story = Story::of(conn, key).key;
    asks::withdraw(conn, (id, &story), (why, session), now)
        .map_err(|wrong| Error::Refused(format!("{wrong}\n{}", asks::waiting(conn, &story))))?;
    mirror::show(
        conn,
        key,
        (
            "status",
            &format!("It took back its ask for a ticket: {}", why.trim()),
        ),
        "app",
        json!({}),
        now,
    );
    Ok(format!("{key}: ask {id} closed; it left My tickets."))
}

fn valid_key(key: &str) -> bool {
    key.split_once('-').is_some_and(|(project, number)| {
        project
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_uppercase())
            && project
                .chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
            && !number.is_empty()
            && number.chars().all(|c| c.is_ascii_digit())
    })
}

/// The ask for a ticket that waits on `key`: its "what".
pub fn needed(conn: &Connection, key: &str) -> Option<String> {
    asks::waiting_for(conn, key).and_then(|one| one["what"].as_str().map(String::from))
}

/// The repo move `name` asks for `key`, checked: the work it moves, or why not. A move needs a watched repo, a
/// different one, and no open PR (that PR is in the old repo).
pub fn move_check(
    state_dir: &StateDir,
    conn: &Connection,
    key: &str,
    name: &str,
) -> Result<Work, Error> {
    let now = Work::of(conn, key).ok_or_else(|| Error::NoSessionWorks(key.to_string()))?;
    let watched: Vec<String> = Settings::of(state_dir)
        .watched()
        .into_iter()
        .map(|repo| repo.name)
        .collect();
    if !watched.iter().any(|one| one == name) {
        return Err(Error::Refused(format!(
            "{name} is not one of your repos: {}",
            watched.join(", ")
        )));
    }
    if now.repo == name {
        return Err(Error::Refused(format!("{key} is in {name} already")));
    }
    if prs::by_ticket(conn)
        .get(key)
        .is_some_and(|prs| prs.iter().any(prs::Pr::open))
    {
        return Err(Error::Refused(format!(
            "{key} has an open PR in {}: it stays there",
            now.repo
        )));
    }
    Ok(now)
}

/// The line of a finished move.
pub fn moved_line(name: &str) -> String {
    format!("Moved to {name}: its session starts there.")
}

#[cfg(test)]
#[path = "tests/words.rs"]
mod tests;
