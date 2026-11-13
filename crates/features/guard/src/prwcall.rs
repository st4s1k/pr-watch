//! PR Watch's own command, `prw`, run only with the words of the kind's table.
use prw_core::action::Word;
use prw_core::wire::Args;

use crate::limits::Limits;
use crate::Error;

const FLAGS: [&str; 1] = ["--state-dir"];

pub fn check(program: &str, args: &[String], limits: &Limits) -> Result<(), Error> {
    if program.contains(['/', '\\']) && program != limits.prw {
        return Err(Error::Refused(format!("run `prw`, not {program}")));
    }
    if let Some(flag) = args.iter().find(|arg| FLAGS.contains(&arg.as_str())) {
        return Err(Error::Refused(format!(
            "{flag} points prw at another state; leave it out"
        )));
    }
    let Some(name) = args.first() else {
        return Err(Error::Refused(format!(
            "`prw` needs a word: {}",
            names(limits)
        )));
    };
    let said = Word::parse(name);
    if said == Some(Word::Guard) {
        return guard_words(args, limits);
    }
    if said.is_some_and(|word| limits.spec.is_retired(word)) {
        return Ok(());
    }
    let Some(word) = limits
        .spec
        .words
        .iter()
        .find(|word| Some(word.name) == said)
    else {
        return Err(Error::Refused(format!(
            "prw {name} is not a word of a {} session. Your words: {}",
            limits.kind.word(),
            names(limits)
        )));
    };
    if asks_help(args) {
        return Ok(());
    }
    let form = args
        .get(1)
        .map(String::as_str)
        .filter(|arg| !arg.starts_with('-'))
        .unwrap_or("");
    if word.name == Word::Sessions {
        return sessions(args);
    }
    // a word with no forms takes its own arguments after it; one with forms takes one of them first. A form that
    // ends in `/` stands for every address that starts with it.
    let has_forms = word.forms.iter().any(|form| !form.is_empty());
    let fits = word.forms.contains(&form)
        || word
            .forms
            .iter()
            .any(|one| one.ends_with('/') && form.starts_with(one));
    if has_forms && !fits {
        let forms: Vec<&str> = word
            .forms
            .iter()
            .copied()
            .filter(|form| !form.is_empty())
            .collect();
        return Err(Error::Refused(format!(
            "prw {name} takes {}",
            forms.join(", ")
        )));
    }
    if word.name == Word::Jira {
        return jira(args, limits);
    }
    Ok(())
}

/// `prw <word> --help` only reads: prw answers it before any action. Read as prw reads it, so a `--help` after `--`
/// or as a flag's value is none.
fn asks_help(args: &[String]) -> bool {
    Args::parse(args).is_ok_and(|args| args.has("--help"))
}

/// `prw guard words <own kind> [--json]` prints the kind's table, as prw's help tells a session; the hook form
/// `prw guard <limits>` stays refused.
fn guard_words(args: &[String], limits: &Limits) -> Result<(), Error> {
    let rest: Vec<&str> = args[1..].iter().map(String::as_str).collect();
    match rest.as_slice() {
        ["words", kind] | ["words", kind, "--json"] | ["words", "--json", kind]
            if *kind == limits.kind.word() =>
        {
            Ok(())
        }
        _ => Err(Error::Refused(format!(
            "prw guard takes words {}",
            limits.kind.word()
        ))),
    }
}

/// `prw sessions <chat> list | read <who> | tell <who> "<text>"`: a chat talks to the sessions of its card, never starts or
/// ends one (PR Watch's own `sessions start` is not a chat's word).
fn sessions(args: &[String]) -> Result<(), Error> {
    let id = args
        .get(1)
        .is_some_and(|id| id.len() == 8 && id.bytes().all(|b| b.is_ascii_hexdigit()));
    if id && ["list", "read", "tell"].contains(&args.get(2).map_or("", String::as_str)) {
        return Ok(());
    }
    Err("prw sessions takes <chat> list | read <who> | tell <who> \"<text>\"".into())
}

/// `prw jira`: a comment, the QA note, or a move with an id, only on the ticket, its story and the story's subtasks; `description
/// put` and `changes --mark` write the ticket or your folders, so no session makes them; the other words only read.
fn jira(args: &[String], limits: &Limits) -> Result<(), Error> {
    let form = args.get(1).map_or("", String::as_str);
    let operands: Vec<&str> = args[1..]
        .iter()
        .map(String::as_str)
        .filter(|arg| !arg.starts_with('-'))
        .collect();
    let key = operands.get(1).copied().unwrap_or("");
    let writes = match form {
        "comment" | "qa" => true,
        "transition" => operands.len() > 2,
        "description" if operands.contains(&"put") => {
            return Err(
                "a session never replaces a description: PR Watch's own Create and Edit do".into(),
            )
        }
        "changes" if args.iter().any(|arg| arg == "--mark") => {
            return Err(
                "a session never marks changes seen: that writes your ticket folders".into(),
            )
        }
        _ => false,
    };
    if !writes
        || limits
            .jira_keys
            .iter()
            .any(|one| one.eq_ignore_ascii_case(key))
    {
        return Ok(());
    }
    Err(Error::Refused(format!(
        "you may write to Jira only on {}, not on {}",
        limits.jira_keys.join(", "),
        if key.is_empty() {
            "a key it cannot read"
        } else {
            key
        }
    )))
}

fn names(limits: &Limits) -> String {
    limits
        .spec
        .words
        .iter()
        .map(|word| word.name.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}
