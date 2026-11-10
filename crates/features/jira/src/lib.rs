//! The jira-ticket skill's words as `prw jira <word>`: fetch, root, sync, text, comment, qa, create, description,
//! transition, changes, attachments, render and login. None takes a site: it is config.json's `jira_site`. With no
//! login each says to run `prw jira login`. What a session may write is the guard's table (prw-guard).
mod adf;
mod attachments;
mod changes;
mod comment;
mod create;
mod description;
mod export;
mod filing;
mod login;
mod mention;
mod qa;
mod render;
mod states;
mod status;
mod transition;
mod worklog;
mod xml;

use std::path::Path;

use prw_core::jira::{Fail, Jira};
use prw_core::wire::{refused, usage, Args, Failure, Reply};

pub use adf::plain;
pub use comment::OWN;
pub use create::{copy_fields, create_value, markdown_to_adf};
pub use status::{comments, status_text};
pub use transition::send as send_transition;
pub use worklog::{body as worklog_body, post as post_worklog, seconds_of};

const WORDS: &str = "prw jira login | fetch <KEY> [file] | root <KEY>... | sync <KEY> [service] | text <KEY>... | comment <KEY> <file> [--update <id>] [--reply-to <id>] [--dry-run] | qa <KEY> <file> [--dry-run] | create <body.md> --project <P> --type <T> --like <KEY> [--parent <KEY>] [--relates <K1,K2>] [--labels <A,B>] [--dry-run] | description <KEY> get|put <file> [--dry-run] | transition <KEY> [<id>] | worklog <KEY> <time> [--comment <text>] [--started <time>] [--dry-run] | changes [--mark] <KEY>... | attachments <KEY> <dir> | render <file.xml> [--comments] [--no-desc]";

/// What a write to Jira came to when it did not fail: sent now, or found there already (a fail is the `Err`).
/// The id is the worklog's or comment's, or the issue's key.
#[derive(Debug, PartialEq, Eq)]
pub enum Wrote {
    Posted(String),
    AlreadyThere(String),
}

/// A Jira failure as the word's one line: no login and a refused one are refused (exit 1), any other broken (exit 2).
pub fn failure(fail: Fail) -> Failure {
    match fail {
        Fail::NoLogin(line) | Fail::Refused(line) => refused(line),
        Fail::Failed { line, .. } => usage(line),
    }
}

fn open(state_dir: &Path) -> Result<Jira, Failure> {
    Jira::open(state_dir).map_err(failure)
}

pub fn run(state_dir: &Path, args: &Args, rest: &[&str]) -> Reply {
    match rest {
        ["login"] => login::run(),
        ["fetch", key] => export::fetch(state_dir, key, None),
        ["fetch", key, file] => export::fetch(state_dir, key, Some(file)),
        ["root", keys @ ..] if !keys.is_empty() => export::root(state_dir, keys),
        ["sync", key] => export::sync(state_dir, key, None),
        ["sync", key, service] => export::sync(state_dir, key, Some(service)),
        ["text", keys @ ..] if !keys.is_empty() => export::text(state_dir, keys),
        ["comment", key, file] => comment::run(state_dir, args, key, file),
        ["qa", key, file] => qa::run(state_dir, args, key, file),
        ["create", body] => create::run(state_dir, args, body),
        ["description", key, "get", file] => description::get(state_dir, key, file),
        ["description", key, "put", file] => description::put(state_dir, args, key, file),
        ["transition", key] => transition::run(state_dir, key, None),
        ["transition", key, id] => transition::run(state_dir, key, Some(id)),
        ["worklog", key, time] => worklog::run(state_dir, args, key, time),
        ["changes", keys @ ..] if !keys.is_empty() => changes::run(state_dir, args, keys),
        ["attachments", key, dir] => attachments::run(state_dir, key, dir),
        ["render", file] => render::run(args, file),
        _ => Err(usage(format!(
            "that is not how prw jira is written: {WORDS}"
        ))),
    }
}
