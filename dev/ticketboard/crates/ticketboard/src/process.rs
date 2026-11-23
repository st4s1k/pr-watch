//! Finding an outside program and running it with a limit: a call that goes past the limit is killed. Git and gh share it.
use std::io::Read;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

const LOOK: Duration = Duration::from_millis(20);

/// Why a program gave no answer: its last words, or that it ran too long.
#[derive(Debug, PartialEq, Eq)]
pub struct Failed(pub String);

/// The program `name`: on PATH, else the first of `places` that is a file.
pub fn find(name: &str, places: &[&str]) -> Option<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path)
        .map(|dir| dir.join(name))
        .chain(places.iter().map(PathBuf::from))
        .find(|file| file.is_file())
}

/// Run `command`, killed after `limit`: its stdout, or why not.
pub fn run(mut command: Command, name: &str, limit: Duration) -> Result<String, Failed> {
    let began = Instant::now();
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|why| Failed(format!("{name} cannot run: {why}")))?;
    let out = drain(child.stdout.take());
    let err = drain(child.stderr.take());
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if began.elapsed() >= limit => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(Failed(format!("{name} took too long")));
            }
            Ok(None) => thread::sleep(LOOK),
            Err(why) => return Err(Failed(format!("{name} cannot be waited for: {why}"))),
        }
    };
    let out = out.join().unwrap_or_default();
    if status.success() {
        return Ok(out);
    }
    let err = err.join().unwrap_or_default();
    Err(Failed(last_words(&err, name)))
}

/// The first line of a program's stderr that is not usage, else that it failed.
fn last_words(err: &str, name: &str) -> String {
    err.lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with("Usage:"))
        .map_or_else(|| format!("{name} failed"), str::to_string)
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
