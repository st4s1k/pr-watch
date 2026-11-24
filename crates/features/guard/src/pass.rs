//! How a call the guard lets through passes, and the hook that says it.
use std::io::Read;
use std::path::Path;
use std::process::ExitCode;

use prw_core::clock;
use prw_core::macwait::Macwait;
use prw_core::session::Kind;
use prw_core::statedir::StateDir;
use prw_core::wire::{json, Args, Reply};
use serde_json::{json, Value};

use crate::refused::Refused;
use crate::tools::ToolCall;
use crate::{limits, Error};

/// How a call the guard lets through passes: a build waits for the computer when it is loaded; a command a handed
/// change lends is said allowed, beyond the session's launch list.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pass {
    Plain,
    Heavy,
    Lent,
}

/// What the hook says on stdout for a lent command: allowed, whatever the launch list holds.
const ALLOWED: &str = r#"{"hookSpecificOutput":{"hookEventName":"PreToolUse","permissionDecision":"allow","permissionDecisionReason":"lent by a handed change"}}"#;

fn of_an_old_chat(limits: &str) -> bool {
    serde_json::from_str::<Value>(limits)
        .is_ok_and(|limits| limits["kind"].as_str() == Some(Kind::Chat.word()))
}

/// The hook: `limits` is the JSON in the settings' command, the call is on stdin.
pub fn hook(limits: &str, in_cache: limits::CacheUsage) -> ExitCode {
    let mut input = String::new();
    let verdict = std::io::stdin()
        .read_to_string(&mut input)
        .map_err(Error::from)
        .and_then(|_| serde_json::from_str::<Value>(&input).map_err(Error::Call))
        .and_then(|call| {
            if of_an_old_chat(limits) {
                return Ok((Pass::Plain, String::new()));
            }
            let limits = limits::Limits::parse(limits, in_cache)?;
            let heavy = ToolCall::of(&call, &limits).check().inspect_err(|line| {
                Refused {
                    kind: limits.kind.word(),
                    call: &call,
                    line,
                }
                .told();
            })?;
            Ok((heavy, call["cwd"].as_str().unwrap_or_default().to_string()))
        });
    match verdict {
        Ok((Pass::Heavy, cwd)) => {
            if let Ok(state_dir) = StateDir::find(None) {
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
