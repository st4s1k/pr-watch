#![allow(clippy::disallowed_methods)]
use std::ffi::OsStr;
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use crate::reach::{reach, says_network, Reach};

const LOOK: Duration = Duration::from_millis(20);

static HALTED: AtomicBool = AtomicBool::new(false);

pub fn halt(on: bool) {
    HALTED.store(on, Ordering::SeqCst);
}

pub fn is_halted() -> bool {
    HALTED.load(Ordering::SeqCst)
}

pub const STOPPED: &str = "was stopped: its check ran past its limit";

fn halted(name: &str) -> Failed {
    Failed::Said(format!("{name} {STOPPED}"))
}

#[derive(Debug)]
pub struct Reply {
    pub out: String,
    pub took: Duration,
}

#[derive(Debug)]
pub enum Failed {
    TimedOut,
    Said(String),
}

impl Failed {
    pub fn reach(&self) -> Reach {
        match self {
            Failed::TimedOut => Reach::Lost,
            Failed::Said(why) => reach(why),
        }
    }

    pub fn is_network(&self) -> bool {
        match self {
            Failed::TimedOut => true,
            Failed::Said(why) => says_network(why),
        }
    }
}

pub fn run(command: Command, name: &str, limit: Duration) -> Result<Reply, Failed> {
    run_with_input(command, name, limit, "")
}

pub fn run_with_input(
    command: Command,
    name: &str,
    limit: Duration,
    input: &str,
) -> Result<Reply, Failed> {
    finished(command, name, limit, input, |err, out| {
        reason(err, out, name)
    })
}

pub fn run_script(
    script: &Path,
    args: &[&OsStr],
    limit: Duration,
    lines: usize,
) -> Result<Reply, Failed> {
    let mut command = Command::new("bash");
    command.arg(script).args(args);
    let name = script.display().to_string();
    finished(command, &name, limit, "", |err, _| tail(err, lines))
}

fn finished(
    mut command: Command,
    name: &str,
    limit: Duration,
    input: &str,
    said: impl FnOnce(&str, &str) -> String,
) -> Result<Reply, Failed> {
    if is_halted() {
        return Err(halted(name));
    }
    let began = Instant::now();
    let mut child = command
        .stdin(if input.is_empty() {
            Stdio::null()
        } else {
            Stdio::piped()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|why| Failed::Said(format!("{name} cannot run: {why}")))?;
    if let Some(mut stdin) = child.stdin.take() {
        let input = input.to_string();
        thread::spawn(move || std::io::Write::write_all(&mut stdin, input.as_bytes()));
    }
    let out = drain(child.stdout.take());
    let err = drain(child.stderr.take());
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if is_halted() => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(halted(name));
            }
            Ok(None) if began.elapsed() >= limit => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(Failed::TimedOut);
            }
            Ok(None) => thread::sleep(LOOK),
            Err(why) => return Err(Failed::Said(format!("{name} cannot be waited for: {why}"))),
        }
    };
    let out = out.join().unwrap_or_default();
    if status.success() {
        return Ok(Reply {
            out,
            took: began.elapsed(),
        });
    }
    let err = err.join().unwrap_or_default();
    Err(Failed::Said(said(&err, &out)))
}

fn tail(err: &str, lines: usize) -> String {
    let all: Vec<&str> = err.lines().collect();
    all[all.len().saturating_sub(lines)..].join("\n")
}

fn reason(err: &str, out: &str, name: &str) -> String {
    if let Some(refusal) = refusal(err) {
        return refusal;
    }
    let line = err
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with("Usage:"))
        .map_or_else(|| format!("{name} failed"), str::to_string);
    match answer_detail(out) {
        Some(detail) => format!("{line}: {detail}"),
        None => line,
    }
}

const REFUSAL_LIMIT: usize = 300;

fn refusal(err: &str) -> Option<String> {
    let lines: Vec<&str> = err.lines().map(str::trim).collect();
    let said = |line: &&str| line.starts_with('!') || line.starts_with("remote:");
    if !lines.iter().any(said) {
        return None;
    }
    let kept: Vec<&str> = lines
        .into_iter()
        .filter(|line| line.starts_with("To ") || said(line))
        .collect();
    Some(kept.join(" ").chars().take(REFUSAL_LIMIT).collect())
}

fn answer_detail(out: &str) -> Option<String> {
    let body: serde_json::Value = serde_json::from_str(out.trim()).ok()?;
    let message = body["message"].as_str().filter(|text| !text.is_empty());
    let errors = body["errors"]
        .as_array()
        .filter(|list| !list.is_empty())
        .map(|list| {
            list.iter()
                .map(|one| one.as_str().map_or_else(|| one.to_string(), str::to_string))
                .collect::<Vec<_>>()
                .join("; ")
        });
    match (message, errors) {
        (Some(message), Some(errors)) => Some(format!("{message} ({errors})")),
        (message, errors) => message.map(str::to_string).or(errors),
    }
}

fn drain(pipe: Option<impl Read + Send + 'static>) -> thread::JoinHandle<String> {
    thread::spawn(move || {
        let mut text = String::new();
        if let Some(mut pipe) = pipe {
            let _ = pipe.read_to_string(&mut text);
        }
        text
    })
}

#[cfg(test)]
#[path = "tests/process.rs"]
mod tests;
