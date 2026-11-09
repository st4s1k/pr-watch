//! The words of a ticket's own session: `prw own | step | pr-staged | ask | unask | question | decided | repo | ticket-needed`. They parse
//! the call and print the answer; what they do is in prw-tickets. The session is the one named in
//! `PR_WATCH_BACKGROUND`, which PR Watch sets in every session it starts.
use std::path::Path;

use prw_core::table::Registry;
use prw_core::wire::{usage, Args, Failure, Reply};
use prw_core::{clock, paths, store};
use prw_sessions::record;
use prw_tickets::{Asked, Restart};

/// True for the words this file answers.
pub fn answers(word: &str) -> bool {
    [
        "claim-ticket",
        "unclaim-ticket",
        "own",
        "step",
        "pr-staged",
        "ask",
        "unask",
        "question",
        "decided",
        "repo",
        "ticket-needed",
        "ticket-needed-done",
    ]
    .contains(&word)
}

fn session() -> String {
    std::env::var("PR_WATCH_BACKGROUND").unwrap_or_default()
}

/// Who runs `claim-ticket`: the Claude session that runs it, else the tool `PR_WATCH_BY` names, else a terminal.
fn claimer() -> String {
    let named = std::env::var("PR_WATCH_BY").unwrap_or_default();
    [session(), named]
        .into_iter()
        .find(|who| !who.is_empty() && who != "pr-watch-ctl")
        .unwrap_or_else(|| "a terminal".into())
}

pub fn run(state_dir: &Path, registry: &Registry, args: &Args, word: &str, rest: &[&str]) -> Reply {
    let mut conn = store::open(&paths::db(state_dir)).map_err(usage)?;
    let (me, now) = (session(), clock::now());
    if let ("claim-ticket", [key]) | ("unclaim-ticket", [key]) = (word, rest) {
        let said = if word == "claim-ticket" {
            prw_tickets::claim(state_dir, registry, &mut conn, (key, &claimer()), now)
        } else {
            prw_tickets::unclaim(state_dir, registry, &mut conn, key, now)
        };
        return said.map(|line| format!("{line}\n")).map_err(usage);
    }
    if let ("own", [key, why]) = (word, rest) {
        let said = prw_tickets::own(state_dir, registry, &mut conn, (key, &claimer(), why), now);
        return said.map(|line| format!("{line}\n")).map_err(usage);
    }
    // a ticket you are on stops its session before its next word
    if let ("step" | "ask" | "question", [key, ..]) = (word, rest) {
        if let Some(line) = prw_tickets::held(&conn, key) {
            return Err(Failure { code: 3, line });
        }
    }
    if let ("step", [key, "pr"]) | ("pr-staged", [key]) = (word, rest) {
        if let Some(line) = prw_tickets::left(state_dir, &conn, key) {
            return Err(Failure { code: 3, line });
        }
    }
    let said = match (word, rest) {
        ("step", [key, step]) => prw_tickets::say_step(registry, &mut conn, &me, (key, step), now),
        ("pr-staged", [key]) => {
            let given = |name| args.flag(name).unwrap_or("");
            let first = prw_tickets::FirstPr {
                title: given("--title"),
                message_file: given("--message-file"),
                body_file: given("--body-file"),
            };
            prw_tickets::open_first_pr(state_dir, registry, &mut conn, (key, &me), &first, now)
        }
        ("ask", [key, ..]) => {
            let asked = round_of(args).ok_or_else(|| usage(ASK_USAGE))?;
            let (line, questions) = prw_tickets::round_lines(&asked).map_err(usage)?;
            let questions =
                if questions.len() > 1 || asked.iter().any(|one| !one.recommended.is_empty()) {
                    questions
                } else {
                    Vec::new()
                };
            prw_tickets::ask(registry, &mut conn, &me, (key, &line, &questions), now)
        }
        ("unask", [key, why @ ..]) if !why.is_empty() => {
            prw_tickets::unask(registry, &mut conn, &me, (key, &why.join(" ")), now)
        }
        ("question", [key]) => {
            let given = ["--for", "--blocks", "--file", "--pr"].map(|name| (name, args.flag(name)));
            prw_tickets::question(&mut conn, key, &given, now)
        }
        ("decided", [key, id, read @ ..]) if !read.is_empty() => {
            prw_tickets::decided(&mut conn, (key, id, &read.join(" ")))
        }
        ("repo", [key, name]) => {
            prw_tickets::move_repo(state_dir, &mut conn, key, name, &Restart::Detached)
        }
        ("ticket-needed", [key]) => prw_tickets::ticket_needed(
            &mut conn,
            &me,
            key,
            (
                args.flag("--what").unwrap_or(""),
                args.flag("--why").unwrap_or(""),
            ),
            now,
        ),
        ("ticket-needed-done", [key, id]) => prw_tickets::ticket_needed_done(
            &mut conn,
            (&me, key, id),
            args.flag("--why").unwrap_or(""),
            now,
        ),
        // the ticket of the session that runs it speaks for its story
        ("ticket-needed-done", [id]) => {
            let key = record::get(&conn, &me)
                .ok()
                .flatten()
                .map(|own| own.key)
                .unwrap_or_default();
            prw_tickets::ticket_needed_done(
                &mut conn,
                (&me, &key, id),
                args.flag("--why").unwrap_or(""),
                now,
            )
        }
        _ => return Err(usage(USAGE)),
    };
    said.map(|line| format!("{line}\n")).map_err(usage)
}

const ASK_USAGE: &str = "usage: prw ask <KEY> \"<question>\" [--recommended \"<answer>\" [--why \"<line>\"]] [\"<question>\" ...]";

/// The questions of `prw ask <KEY> <words>`: a text starts a question, --recommended and --why set the question just
/// before them. None for no question, or a flag with no question before it or no value.
fn round_of(args: &Args) -> Option<Vec<Asked>> {
    let mut asked: Vec<Asked> = args.words()[2..]
        .iter()
        .map(|text| Asked {
            question: text.to_string(),
            ..Asked::default()
        })
        .collect();
    for name in ["--recommended", "--why"] {
        for (before, value) in args.placed(name) {
            // the words before the flag include `ask` and the key: the question just before it is one after those
            let one = asked.get_mut(before.checked_sub(3)?)?;
            let value = value?.to_string();
            if name == "--recommended" {
                one.recommended = value;
            } else {
                one.why = value;
            }
        }
    }
    (!asked.is_empty()).then_some(asked)
}

const USAGE: &str = "usage: prw claim-ticket <KEY> | unclaim-ticket <KEY> | own <KEY> \"<why>\" | pr-staged <KEY> --title \"<title>\" --message-file <file> --body-file <file> | step <KEY> read|plan|planned|build|test|pr|done | ask <KEY> \"<question>\" [--recommended \"<answer>\" [--why \"<line>\"]] [\"<question>\" ...] | unask <KEY> \"<why>\" | question <KEY> --for <role> --blocks <what|none> --file <json> [--pr <repo>#<PR>] | decided <KEY> <id> \"<what it read>\" | repo <KEY> <repo> | ticket-needed <KEY> --what \"<line>\" --why \"<line>\" | ticket-needed-done [<KEY>] <id> --why \"<line>\"";
