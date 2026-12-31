use std::any::Any;
use std::io::Read;
use std::path::Path;
use std::process::ExitCode;

use prw_action::wire::{json, Args};
use prw_core::cli::guardreply::GuardReply;
use prw_core::cli::guardverdict::GuardVerdict;
use prw_core::cli::Cli;
use prw_core::errorreport::ErrorReporter;
use prw_core::macwait::{Macwait, Wait};
use prw_core::session::Kind;
use prw_types::clock;
use prw_types::failure::Reply;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::error::Fault;
use crate::reason_given::ReasonGiven;
use crate::refused::Refused;
use crate::tools::ToolCall;
use crate::{kinds, limits, Error};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pass {
    Allowed,
    Plain,
    Heavy,
    Lent,
}

pub(crate) struct Hook<'a> {
    pub(crate) cli: Cli,
    pub(crate) limits: &'a str,
    pub(crate) in_cache: limits::CacheUsage,
    pub(crate) locate: limits::Locate,
    pub(crate) tracked: limits::Tracked,
    pub(crate) wait: fn(&StateDir, &str),
    pub(crate) errors: &'a dyn ErrorReporter,
}

impl Hook<'_> {
    fn known_kind(&self) -> Option<&'static str> {
        serde_json::from_str::<Value>(self.limits)
            .ok()
            .and_then(|value| value["kind"].as_str().and_then(kinds::parse))
            .map(Kind::word)
    }

    fn panic_text(payload: &(dyn Any + Send)) -> String {
        if let Some(msg) = payload.downcast_ref::<&str>() {
            (*msg).to_string()
        } else if let Some(msg) = payload.downcast_ref::<String>() {
            msg.clone()
        } else {
            "panic".to_string()
        }
    }

    pub(crate) fn run(&self, reader: &mut dyn Read, state_dir: Option<&StateDir>) -> GuardReply {
        self.run_with_judge(reader, state_dir, |call, parsed, dir| {
            let pass = ToolCall::of(call, parsed, dir).check()?;
            ReasonGiven::of(call, parsed).check()?;
            Ok(pass)
        })
    }

    pub(crate) fn run_with_judge<F>(
        &self,
        reader: &mut dyn Read,
        state_dir: Option<&StateDir>,
        judge: F,
    ) -> GuardReply
    where
        F: FnOnce(&Value, &limits::Limits, Option<&StateDir>) -> Result<Pass, Error>,
    {
        let kind = self.known_kind();
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut input = String::new();
            reader
                .read_to_string(&mut input)
                .map_err(Error::from)
                .and_then(|_| serde_json::from_str::<Value>(&input).map_err(Error::Call))
                .and_then(|call| {
                    if of_an_old_chat(self.limits) {
                        return Ok((Pass::Plain, String::new()));
                    }
                    let parsed = limits::Limits::parse(
                        self.cli,
                        self.limits,
                        self.in_cache,
                        self.locate,
                        self.tracked,
                    )?;
                    let pass = judge(&call, &parsed, state_dir).inspect_err(|line| {
                        if let Fault::Refusal(_) = line.fault() {
                            Refused {
                                kind: parsed.kind.word(),
                                call: &call,
                                line,
                                state_dir,
                            }
                            .told(self.errors);
                        }
                    })?;
                    Ok((pass, call["cwd"].as_str().unwrap_or_default().to_string()))
                })
        }));
        let mapped = match outcome {
            Ok(Ok((pass, cwd))) => Ok(Ok(match pass {
                Pass::Allowed => GuardVerdict::Allow,
                Pass::Heavy => {
                    if let Some(state_dir) = state_dir {
                        (self.wait)(state_dir, &cwd);
                    }
                    GuardVerdict::Heavy(cwd)
                }
                Pass::Lent => GuardVerdict::Lent,
                Pass::Plain => GuardVerdict::Plain,
            })),
            Ok(Err(why)) => {
                if why.fault() == Fault::Broke {
                    Refused::broke(state_dir, self.errors, kind, &why.to_string());
                }
                Ok(Err(why.to_string()))
            }
            Err(payload) => {
                let what = Self::panic_text(&*payload);
                Refused::broke(state_dir, self.errors, kind, &format!("panic: {what}"));
                Err(())
            }
        };
        self.cli.provider().guard_reply(mapped)
    }
}

fn of_an_old_chat(limits: &str) -> bool {
    serde_json::from_str::<Value>(limits)
        .is_ok_and(|limits| limits["kind"].as_str() == Some(Kind::Chat.word()))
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
    let mut stdin = std::io::stdin();
    let reply = Hook {
        cli,
        limits,
        in_cache,
        locate,
        tracked,
        wait: |state_dir, cwd| Macwait::new(state_dir).hold(cwd),
        errors,
    }
    .run(&mut stdin, state_dir.as_ref());
    if let Some(line) = reply.stdout {
        println!("{line}");
    }
    if let Some(line) = reply.stderr {
        eprintln!("{line}");
    }
    ExitCode::from(reply.code)
}

pub fn mac_waits(state_dir: &StateDir, args: &Args) -> Reply {
    let mut marks = Macwait::new(state_dir).live();
    marks.retain(|mark| mark.wait == Wait::Mac);
    if args.json() {
        return Ok(json(json!({ "waits": marks })));
    }
    let lines: Vec<String> = marks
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
                "{who} waits for {} since {} (pid {})\n",
                prw_types::System::current().the_computer(),
                clock::stamp(mark.since),
                mark.pid
            )
        })
        .collect();
    Ok(lines.concat())
}

#[cfg(test)]
#[path = "tests/pass.rs"]
mod tests;
