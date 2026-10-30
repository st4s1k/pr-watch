//! The words of a ticket's own session: `prw step | ask | unask | question | decided | repo | ticket-needed`. They parse
//! the call and print the answer; what they do is in prw-tickets. The session is the one named in
//! `PR_WATCH_BACKGROUND`, which PR Watch sets in every session it starts.
use std::path::Path;

use prw_core::table::Registry;
use prw_core::wire::{usage, Args, Reply};
use prw_core::{clock, paths, store};
use prw_tickets::Restart;

/// True for the words this file answers.
pub fn answers(word: &str) -> bool {
    [
        "step",
        "ask",
        "unask",
        "question",
        "decided",
        "repo",
        "ticket-needed",
    ]
    .contains(&word)
}

fn session() -> String {
    std::env::var("PR_WATCH_BACKGROUND").unwrap_or_default()
}

pub fn run(state_dir: &Path, registry: &Registry, args: &Args, word: &str, rest: &[&str]) -> Reply {
    let mut conn = store::open(&paths::db(state_dir)).map_err(usage)?;
    let (me, now) = (session(), clock::now());
    let said = match (word, rest) {
        ("step", [key, step]) => prw_tickets::say_step(registry, &mut conn, &me, (key, step), now),
        ("ask", [key, text @ ..]) if !text.is_empty() => {
            prw_tickets::ask(registry, &mut conn, &me, (key, &text.join(" ")), now)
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
            key,
            (
                args.flag("--what").unwrap_or(""),
                args.flag("--why").unwrap_or(""),
            ),
        ),
        _ => return Err(usage(USAGE)),
    };
    said.map(|line| format!("{line}\n")).map_err(usage)
}

const USAGE: &str = "usage: prw step <KEY> read|plan|planned|build|test|pr|done | ask <KEY> \"<question>\" | unask <KEY> \"<why>\" | question <KEY> --for <role> --blocks <what|none> --file <json> [--pr <repo>#<PR>] | decided <KEY> <id> \"<what it read>\" | repo <KEY> <repo> | ticket-needed <KEY> --what \"<line>\" --why \"<line>\"";
