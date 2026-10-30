//! Running an outside program with a limit: a call that goes past it is killed. The gh and git adapters share it.
use std::io::Read;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

const LOOK: Duration = Duration::from_millis(20);

/// One call's answer and how long it took.
pub struct Reply {
    pub out: String,
    pub took: Duration,
}

#[derive(Debug)]
pub enum Failed {
    /// The call went past its limit and was killed.
    TimedOut,
    /// The program said no, or could not run: its last words.
    Said(String),
}

/// Run `command` (its program, arguments and environment set by the adapter), killed after `limit`.
pub fn run(mut command: Command, name: &str, limit: Duration) -> Result<Reply, Failed> {
    let began = Instant::now();
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|why| Failed::Said(format!("{name} cannot run: {why}")))?;
    let out = drain(child.stdout.take());
    let err = drain(child.stderr.take());
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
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
    Err(Failed::Said(
        err.lines()
            .last()
            .unwrap_or(&format!("{name} failed"))
            .trim()
            .to_string(),
    ))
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
