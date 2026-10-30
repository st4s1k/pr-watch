//! prw: PR Watch's own commands, one word each. This file only wires: the words are in `words` and `state`, the
//! tables come from the feature crates, and everything that touches the outside is in prw-core.
mod cards;
mod check;
mod flowwords;
mod state;
mod words;

use std::process::ExitCode;

use prw_core::table::Registry;
use prw_core::wire::{finish, usage, Args, Reply};
use prw_core::{home, log};

const WORDS: &str =
    "version, db, paths, tables, state, check, logs rotate, daily, serve, quit, cards, libfile";

fn main() -> ExitCode {
    let raw: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    match raw.split_first() {
        Some((word, rest)) if word == "libfile" => prw_libfile::run(rest),
        _ => finish(run(&raw)),
    }
}

/// The tables of every feature.
fn registry() -> Registry {
    let mut registry = Registry::default();
    prw_pr::register(&mut registry);
    prw_tickets::register(&mut registry);
    prw_sessions::register(&mut registry);
    prw_reviews::register(&mut registry);
    registry
}

fn run(raw: &[String]) -> Reply {
    let args = Args::parse(raw)?;
    let state_dir = home::state_dir(args.flag("--state-dir")).map_err(usage)?;
    log::init(&state_dir);
    let words = args.words();
    match words.as_slice() {
        ["version"] => Ok(words::version(&args)),
        ["db"] => words::db(&state_dir, &args),
        ["paths"] => Ok(words::paths(&state_dir, &args)),
        ["tables"] => Ok(words::tables(&state_dir, &registry(), &args)),
        ["logs", "rotate"] => words::rotate(&state_dir),
        ["daily"] => words::daily(&state_dir, &registry()),
        ["state", rest @ ..] => state::run(&state_dir, &registry(), &args, rest),
        ["check"] => check::run(&state_dir, &registry(), &args),
        ["serve"] => prw_serve::run(&state_dir, &args, registry()),
        ["cards"] => cards::run(&state_dir, &registry(), &args),
        ["quit"] => prw_serve::quit(&state_dir),
        _ => Err(usage(format!(
            "{} is not a word of prw: {WORDS}",
            words.join(" ")
        ))),
    }
}
