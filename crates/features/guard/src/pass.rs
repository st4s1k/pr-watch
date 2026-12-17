use std::fmt::Write as _;
use std::io::Read;
use std::path::Path;
use std::process::ExitCode;

use prw_action::wire::{json, Args};
use prw_core::cli::guardverdict::GuardVerdict;
use prw_core::cli::Cli;
use prw_core::errorreport::ErrorReporter;
use prw_core::macwait::Macwait;
use prw_core::session::Kind;
use prw_types::clock;
use prw_types::failure::Reply;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::refused::Refused;
use crate::tools::ToolCall;
use crate::{limits, Error};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pass {
    Plain,
    Heavy,
    Lent,
}

fn of_an_old_chat(limits: &str) -> bool {
    serde_json::from_str::<Value>(limits)
        .is_ok_and(|limits| limits["kind"].as_str() == Some(Kind::Chat.word()))
}

pub fn hook(
    limits: &str,
    in_cache: limits::CacheUsage,
    locate: limits::Locate,
    tracked: limits::Tracked,
    errors: &dyn ErrorReporter,
) -> ExitCode {
    hook_for(Cli::Claude, limits, in_cache, locate, tracked, errors)
}

pub fn hook_for(
    cli: Cli,
    limits: &str,
    in_cache: limits::CacheUsage,
    locate: limits::Locate,
    tracked: limits::Tracked,
    errors: &dyn ErrorReporter,
) -> ExitCode {
    let state_dir = StateDir::find(None).ok();
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut input = String::new();
        std::io::stdin()
            .read_to_string(&mut input)
            .map_err(Error::from)
            .and_then(|_| serde_json::from_str::<Value>(&input).map_err(Error::Call))
            .and_then(|call| {
                if of_an_old_chat(limits) {
                    return Ok((Pass::Plain, String::new()));
                }
                let limits = limits::Limits::parse(cli, limits, in_cache, locate, tracked)?;
                let state_dir = state_dir.as_ref();
                let heavy = ToolCall::of(&call, &limits, state_dir)
                    .check()
                    .inspect_err(|line| {
                        Refused {
                            kind: limits.kind.word(),
                            call: &call,
                            line,
                            state_dir,
                        }
                        .told(errors);
                    })?;
                Ok((heavy, call["cwd"].as_str().unwrap_or_default().to_string()))
            })
    }));
    let mapped = outcome.map_err(|_| ()).map(|res| {
        res.map(|(pass, cwd)| match pass {
            Pass::Heavy => {
                if let Some(state_dir) = &state_dir {
                    Macwait::new(state_dir).hold(&cwd);
                }
                GuardVerdict::Heavy(cwd)
            }
            Pass::Lent => GuardVerdict::Lent,
            Pass::Plain => GuardVerdict::Plain,
        })
        .map_err(|why| why.to_string())
    });
    let reply = cli.provider().guard_reply(mapped);
    if let Some(line) = reply.stdout {
        println!("{line}");
    }
    if let Some(line) = reply.stderr {
        eprintln!("{line}");
    }
    ExitCode::from(reply.code)
}

pub fn mac_waits(state_dir: &StateDir, args: &Args) -> Reply {
    let marks = Macwait::new(state_dir).live();
    if args.json() {
        return Ok(json(json!({ "waits": marks })));
    }
    Ok(marks.iter().fold(String::new(), |mut out, mark| {
        let who = mark.key.clone().unwrap_or_else(|| {
            Path::new(&mark.folder)
                .file_name()
                .map_or("a session".into(), |name| {
                    name.to_string_lossy().into_owned()
                })
        });
        let _ = writeln!(
            out,
            "{who} waits for the Mac since {} (pid {})",
            clock::stamp(mark.since),
            mark.pid
        );
        out
    }))
}
