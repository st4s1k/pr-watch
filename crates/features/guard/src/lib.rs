//! The guard: the line between PR Watch's sessions and your computer. `prw guard <limits>` is the PreToolUse hook of a
//! session (the tool call's JSON on stdin); a refusal is exit 2 and one line saying what to do instead. Each kind of
//! session has one word table (`kinds`); the permission rules and the first prompt's block come from it (`words`).
mod bash;
mod builds;
mod ghcall;
mod gitcall;
mod keptoff;
mod kinds;
mod limits;
mod prwcall;
mod reads;
mod refused;
mod shell;
mod tools;
mod words;

/// How a call the guard lets through passes: a build waits for the computer when it is loaded; a command a handed
/// change lends is said allowed, beyond the session's launch list.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pass {
    Plain,
    Heavy,
    Lent,
}

use std::io::Read;
use std::path::Path;
use std::process::ExitCode;

use prw_core::macwait::Macwait;
use prw_core::statedir::StateDir;
use prw_core::wire::{json, usage, Args, Reply};
use prw_core::{clock, home};
use serde_json::{json, Value};

pub use builds::starts_build;
pub use kinds::{has_word, names as kind_names, parse as parse_kind, says, spec, Spec};
pub use words::{block, permissions, skill_name};

/// What the hook says on stdout for a lent command: allowed, whatever the launch list holds.
const ALLOWED: &str = r#"{"hookSpecificOutput":{"hookEventName":"PreToolUse","permissionDecision":"allow","permissionDecisionReason":"lent by a handed change"}}"#;

/// The hook: `limits` is the JSON in the settings' command, the call is on stdin.
pub fn hook(limits: &str) -> ExitCode {
    let mut input = String::new();
    let verdict = std::io::stdin()
        .read_to_string(&mut input)
        .map_err(|why| format!("it could not read this call ({why})"))
        .and_then(|_| {
            serde_json::from_str::<Value>(&input)
                .map_err(|why| format!("it could not read this call ({why})"))
        })
        .and_then(|call| {
            let limits = limits::Limits::parse(limits)?;
            let heavy = tools::check(&call, &limits).inspect_err(|line| {
                refused::told(limits.kind.word(), &call, line);
            })?;
            Ok((heavy, call["cwd"].as_str().unwrap_or_default().to_string()))
        });
    match verdict {
        Ok((Pass::Heavy, cwd)) => {
            if let Ok(state_dir) = home::state_dir(None) {
                Macwait::new(&state_dir).hold(&cwd);
            }
            ExitCode::SUCCESS
        }
        Ok((Pass::Lent, _)) => {
            println!("{ALLOWED}");
            ExitCode::SUCCESS
        }
        Ok((Pass::Plain, _)) => ExitCode::SUCCESS,
        Err(line) => {
            eprintln!("PR Watch's guard: {line}.");
            ExitCode::from(2)
        }
    }
}

/// `prw guard words <kind> [--json]`: the kind's table, and the block of its first prompt.
pub fn kind_words(args: &Args, kind: &str) -> Reply {
    let kind = kinds::parse(kind)
        .ok_or_else(|| usage(format!("{kind} is no kind of session: {}", kinds::names())))?;
    if args.json() {
        return Ok(json(words::table(kind)));
    }
    Ok(words::block(kind))
}

/// `prw mac-waits [--json]`: the sessions that wait for the computer now.
pub fn mac_waits(state_dir: &StateDir, args: &Args) -> Reply {
    let marks = Macwait::new(state_dir).live();
    if args.json() {
        return Ok(json(json!({ "waits": marks })));
    }
    Ok(marks
        .iter()
        .map(|mark| {
            let who = mark.key.clone().unwrap_or_else(|| {
                Path::new(&mark.folder)
                    .file_name()
                    .map_or("a session".into(), |name| {
                        name.to_string_lossy().into_owned()
                    })
            });
            format!(
                "{who} waits for the Mac since {} (pid {})\n",
                clock::stamp(mark.since),
                mark.pid
            )
        })
        .collect())
}
