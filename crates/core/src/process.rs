use std::cell::Cell;
use std::io::{self, Read};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use wait_timeout::ChildExt;

use crate::processgroup::ProcessGroup;
use crate::processtree::ProcessTree;
use crate::reach::Reach;

const SLICE: Duration = Duration::from_millis(100);
#[cfg(unix)]
const STOP_GRACE: Duration = Duration::from_secs(2);
const OUTPUT_LIMIT: Duration = Duration::from_secs(10);

static HALTED: AtomicBool = AtomicBool::new(false);

pub fn halt(on: bool) {
    HALTED.store(on, Ordering::SeqCst);
}

thread_local! {
    static BESIDE: Cell<bool> = const { Cell::new(false) };
}

struct Beside;

impl Drop for Beside {
    fn drop(&mut self) {
        BESIDE.set(false);
    }
}

pub fn beside_the_check<R>(work: impl FnOnce() -> R) -> R {
    BESIDE.set(true);
    let _beside = Beside;
    work()
}

pub fn is_halted() -> bool {
    HALTED.load(Ordering::SeqCst) && !BESIDE.get()
}

pub const STOPPED: &str = "was stopped: its check ran past its limit";

fn halted(name: &str) -> Failed {
    Failed::Halted(format!("{name} {STOPPED}"))
}

#[derive(Debug)]
pub struct Reply {
    pub out: String,
    pub took: Duration,
}

#[derive(Debug)]
pub struct Raw {
    pub code: i32,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
    pub took: Duration,
}

#[derive(Debug)]
pub enum Failed {
    TimedOut,
    Halted(String),
    Reach { reach: Reach, why: String },
    Said(String),
}

impl std::fmt::Display for Failed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Failed::TimedOut => f.write_str(STOPPED),
            Failed::Halted(why) | Failed::Reach { why, .. } | Failed::Said(why) => f.write_str(why),
        }
    }
}

impl Failed {
    pub fn from_reach(reach: Reach, why: String) -> Failed {
        if reach == Reach::Answered {
            Failed::Said(why)
        } else {
            Failed::Reach { reach, why }
        }
    }

    pub fn reach(&self) -> Reach {
        match self {
            Failed::TimedOut | Failed::Halted(_) => Reach::Lost,
            Failed::Reach { reach, .. } => *reach,
            Failed::Said(_) => Reach::Answered,
        }
    }

    pub fn is_network(&self) -> bool {
        match self {
            Failed::TimedOut => true,
            Failed::Halted(_) | Failed::Said(_) => false,
            Failed::Reach { reach, .. } => reach.is_network(),
        }
    }
}

pub fn run(command: Command, name: &str, limit: Duration) -> Result<Reply, Failed> {
    run_with_input(command, name, limit, "")
}

pub fn run_raw(command: Command, name: &str, limit: Duration) -> Result<Raw, Failed> {
    spawn_and_wait(command, name, limit, "")
}

pub fn run_quiet(mut command: Command, name: &str, limit: Duration) -> Result<(), Failed> {
    if is_halted() {
        return Err(halted(name));
    }
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    let child = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|why| Failed::Reach {
            reach: Reach::Turned,
            why: format!("{name} cannot run: {why}"),
        })?;
    let status = wait_child(child, name, limit)?;
    if status.success() {
        Ok(())
    } else {
        Err(Failed::Said(format!("{name} failed")))
    }
}

pub fn wait_child(child: Child, name: &str, limit: Duration) -> Result<ExitStatus, Failed> {
    let mut spawned = Spawned::new(child);
    if is_halted() {
        spawned.stop();
        return Err(halted(name));
    }
    let began = Instant::now();
    spawned.wait(
        name,
        || began.elapsed() >= limit,
        || limit.saturating_sub(began.elapsed()),
    )
}

struct Spawned {
    child: Child,
    tree: Option<ProcessTree>,
}

impl Spawned {
    fn new(child: Child) -> Self {
        let tree = ProcessTree::follow(child.id());
        Self { child, tree }
    }

    fn wait(
        &mut self,
        name: &str,
        mut timed_out: impl FnMut() -> bool,
        left: impl Fn() -> Duration,
    ) -> Result<ExitStatus, Failed> {
        loop {
            match self.child.wait_timeout(left().min(SLICE)) {
                Ok(Some(status)) => return Ok(status),
                Ok(None) if is_halted() => {
                    self.stop();
                    return Err(halted(name));
                }
                Ok(None) if timed_out() => {
                    self.stop();
                    return Err(Failed::TimedOut);
                }
                Ok(None) => {}
                Err(why) => {
                    return Err(Failed::Said(format!("{name} cannot be waited for: {why}")))
                }
            }
        }
    }

    fn end_group(&self) {
        ProcessGroup::force(self.child.id());
        ProcessTree::terminate(self.tree.as_ref());
    }

    #[cfg(unix)]
    fn ask_to_end(&mut self) {
        ProcessGroup::term(self.child.id());
        let asked = Instant::now();
        while asked.elapsed() < STOP_GRACE && matches!(self.child.wait_timeout(SLICE), Ok(None)) {}
    }

    fn stop(&mut self) {
        #[cfg(unix)]
        self.ask_to_end();
        self.end_group();
        if let Err(why) = self.child.kill() {
            if why.kind() != io::ErrorKind::InvalidInput {
                tracing::debug!(%why, "could not kill child process");
            }
        }
        if let Err(why) = self.child.wait() {
            tracing::debug!(%why, "could not wait on stopped child process");
        }
    }
}

pub fn command_output(program: &str, args: &[&str]) -> String {
    let mut command = Command::new(program);
    command.args(args).env("LC_ALL", "C");
    run_raw(command, program, OUTPUT_LIMIT)
        .map(|raw| String::from_utf8_lossy(&raw.stdout).into_owned())
        .unwrap_or_default()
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

fn finished(
    command: Command,
    name: &str,
    limit: Duration,
    input: &str,
    said: impl FnOnce(&str, &str) -> String,
) -> Result<Reply, Failed> {
    let raw = spawn_and_wait(command, name, limit, input)?;
    if raw.code == 0 {
        return Ok(Reply {
            out: String::from_utf8_lossy(&raw.stdout).into_owned(),
            took: raw.took,
        });
    }
    let out = String::from_utf8_lossy(&raw.stdout);
    let err = String::from_utf8_lossy(&raw.stderr);
    Err(Failed::Said(said(&err, &out)))
}

fn spawn_and_wait(
    command: Command,
    name: &str,
    limit: Duration,
    input: &str,
) -> Result<Raw, Failed> {
    spawn_and_wait_until(
        command,
        name,
        input,
        |began| began.elapsed() >= limit,
        |began| limit.saturating_sub(began.elapsed()),
    )
}

fn spawn_and_wait_until(
    mut command: Command,
    name: &str,
    input: &str,
    mut timed_out: impl FnMut(Instant) -> bool,
    remaining: impl Fn(Instant) -> Duration,
) -> Result<Raw, Failed> {
    if is_halted() {
        return Err(halted(name));
    }
    let began = Instant::now();
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    let child = command
        .stdin(if input.is_empty() {
            Stdio::null()
        } else {
            Stdio::piped()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|why| Failed::Reach {
            reach: Reach::Turned,
            why: format!("{name} cannot run: {why}"),
        })?;
    let mut spawned = Spawned::new(child);
    if let Some(mut stdin) = spawned.child.stdin.take() {
        let input = input.to_string();
        thread::spawn(move || std::io::Write::write_all(&mut stdin, input.as_bytes()));
    }
    let out = drain(spawned.child.stdout.take());
    let err = drain(spawned.child.stderr.take());
    let status = spawned.wait(name, || timed_out(began), || remaining(began))?;
    let stdout = match out.recv_timeout(remaining(began)) {
        Ok(bytes) => bytes,
        Err(RecvTimeoutError::Timeout) => {
            spawned.end_group();
            return Err(Failed::TimedOut);
        }
        Err(RecvTimeoutError::Disconnected) => Vec::new(),
    };
    let stderr = match err.recv_timeout(remaining(began)) {
        Ok(bytes) => bytes,
        Err(RecvTimeoutError::Timeout) => {
            spawned.end_group();
            return Err(Failed::TimedOut);
        }
        Err(RecvTimeoutError::Disconnected) => Vec::new(),
    };
    Ok(Raw {
        code: status.code().unwrap_or(-1),
        stdout,
        stderr,
        took: began.elapsed(),
    })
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

fn drain(pipe: Option<impl Read + Send + 'static>) -> mpsc::Receiver<Vec<u8>> {
    let (tx, rx) = mpsc::sync_channel(1);
    thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Some(mut pipe) = pipe {
            if let Err(why) = pipe.read_to_end(&mut bytes) {
                tracing::debug!(%why, "could not drain child pipe");
            }
        }
        if tx.send(bytes).is_err() {
            tracing::debug!("child pipe reader dropped before drain finished");
        }
    });
    rx
}

#[cfg(test)]
#[path = "tests/process.rs"]
mod tests;
