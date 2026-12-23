use std::io::Read;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

const LOOK: Duration = Duration::from_millis(20);

#[derive(Debug, PartialEq, Eq)]
pub struct Failed(pub String);

pub fn find(name: &str, places: &[&str]) -> Option<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path)
        .map(|dir| dir.join(name))
        .chain(places.iter().map(PathBuf::from))
        .find(|file| file.is_file())
}

pub fn run(command: Command, name: &str, limit: Duration) -> Result<String, Failed> {
    read(command, name, limit, &[]).map(|(_, out)| out)
}

pub fn read(
    mut command: Command,
    name: &str,
    limit: Duration,
    also: &[i32],
) -> Result<(i32, String), Failed> {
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
    let code = status.code().unwrap_or(-1);
    if status.success() || also.contains(&code) {
        return Ok((code, out));
    }
    let err = err.join().unwrap_or_default();
    Err(Failed(last_words(&err, name)))
}

fn last_words(err: &str, name: &str) -> String {
    err.lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with("Usage:"))
        .map_or_else(|| format!("{name} failed"), str::to_string)
}

fn drain(pipe: Option<impl Read + Send + 'static>) -> thread::JoinHandle<String> {
    thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Some(mut pipe) = pipe {
            let _ = pipe.read_to_end(&mut bytes);
        }
        String::from_utf8_lossy(&bytes).into_owned()
    })
}

#[cfg(test)]
#[path = "tests/process.rs"]
mod tests;
