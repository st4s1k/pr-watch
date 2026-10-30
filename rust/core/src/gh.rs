//! The gh adapter: gh is found per system (PATH first, which also knows `.exe` and `.cmd` on Windows; then the places
//! Homebrew and the installers use), and every call has a limit: a call that goes past it is killed. Its stand-in in
//! tests is the testkit's fake gh, first on PATH.
use std::io::Read;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

/// Where gh lives when it is not on PATH.
const PLACES: [&str; 4] = [
    "/opt/homebrew/bin/gh",
    "/usr/local/bin/gh",
    "/home/linuxbrew/.linuxbrew/bin/gh",
    "C:\\Program Files\\GitHub CLI\\gh.exe",
];

const LOOK: Duration = Duration::from_millis(20);

pub struct Gh {
    program: PathBuf,
}

/// One call's answer and how long it took.
pub struct Reply {
    pub out: String,
    pub took: Duration,
}

#[derive(Debug)]
pub enum Failed {
    /// The call went past its limit and was killed.
    TimedOut,
    /// gh said no, or could not run: its last words.
    Said(String),
}

impl Gh {
    pub fn find() -> Result<Gh, String> {
        let program = which::which("gh")
            .ok()
            .or_else(|| {
                PLACES
                    .iter()
                    .map(PathBuf::from)
                    .find(|place| place.is_file())
            })
            .ok_or("gh is not installed: PR Watch reads GitHub through it")?;
        Ok(Gh { program })
    }

    /// `gh <args>` for `host` (github.com when empty), killed after `limit`.
    pub fn call(&self, host: &str, args: &[String], limit: Duration) -> Result<Reply, Failed> {
        let began = Instant::now();
        let mut command = Command::new(&self.program);
        command.args(args);
        if !host.is_empty() && host != "github.com" {
            command.args(["--hostname", host]);
        }
        let mut child = command
            .env("GH_PROMPT_DISABLED", "1")
            .env("GH_NO_UPDATE_NOTIFIER", "1")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|why| Failed::Said(format!("gh cannot run: {why}")))?;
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
                Err(why) => return Err(Failed::Said(format!("gh cannot be waited for: {why}"))),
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
            err.lines().last().unwrap_or("gh failed").trim().to_string(),
        ))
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
