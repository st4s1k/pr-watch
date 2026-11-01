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
    Err(Failed::Said(reason(&err, name)))
}

/// Why a program failed: the first non-empty line of its stderr that is not usage (gh prints the error, then usage).
fn reason(err: &str, name: &str) -> String {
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
mod tests {
    use super::reason;

    #[test]
    fn the_reason_is_the_error_line_not_the_blank_line_or_usage_after_it() {
        let err = "unknown flag: --hostname\n\nUsage:  gh release download [<tag>] [flags]\n\nFlags:\n  -D, --dir string\n\n";
        assert_eq!(reason(err, "gh"), "unknown flag: --hostname");
    }

    #[test]
    fn a_silent_failure_says_the_program_failed() {
        assert_eq!(reason("\n  \n", "gh"), "gh failed");
    }
}
