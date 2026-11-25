// The part `macos`: macOS checks each new program at its first start (syspolicyd) unless the terminal is under Developer
// Tools; the maintainer, 2026-11-02: Rust ships waited an hour, a listed Ghostty started a new program in 0.13 s.
// PRW_FIRST_START_MS stands in for the timing (the tests); the wait stops at 5 s. Never fails setup.
use super::Setup;
use crate::which::Which;
use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// The most a timing waits
const CAP: Duration = Duration::from_secs(5);

/// The timing of a new program's first start, as one type
pub struct FirstStart;

impl FirstStart {
    /// A made-up time from the environment, in ms; none when the variable is not set
    fn from_env(name: &str) -> Option<u64> {
        std::env::var(name)
            .ok()
            .filter(|v| !v.is_empty())
            .map(|v| v.parse().unwrap_or(0))
    }

    /// How long `cmd` takes to run, in ms, 5 s at most
    fn timed(mut cmd: Command) -> Option<u64> {
        let start = Instant::now();
        let mut child = cmd
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        loop {
            if child.try_wait().ok()?.is_some() {
                return Some(start.elapsed().as_millis() as u64);
            }
            if start.elapsed() >= CAP {
                let _ = child.kill();
                let _ = child.wait();
                return Some(CAP.as_millis() as u64);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// A tiny new program in a folder of its own, made for one timing; `run` gets its path and the folder goes after
    fn with_new_program(run: impl FnOnce(&Path) -> Option<u64>) -> Option<u64> {
        let dir = std::env::temp_dir().join(format!("prw-first-start-{}", std::process::id()));
        fs::create_dir_all(&dir).ok()?;
        let (source, program) = (dir.join("t.c"), dir.join("t"));
        let timing = fs::write(&source, "int main(void){return 0;}\n")
            .ok()
            .filter(|_| Setup::quiet(Command::new("cc").arg("-o").arg(&program).arg(&source)))
            .and_then(|()| run(&program));
        let _ = fs::remove_dir_all(&dir);
        timing
    }

    pub fn ensure(s: &mut Setup) {
        println!("macOS first-start check");
        let ms = match Self::from_env("PRW_FIRST_START_MS") {
            Some(ms) => ms,
            None => {
                if Which::on_path("cc").is_none() {
                    s.say("no compiler: not timed");
                    return;
                }
                let Some(ms) = Self::with_new_program(|program| Self::timed(Command::new(program)))
                else {
                    s.say("not timed");
                    return;
                };
                ms
            }
        };
        if ms > 1000 {
            s.say(format!("macOS checks each new program before it starts ({} s): add your terminal under System Settings › Privacy & Security › Developer Tools", ms / 1000));
        } else {
            s.say(format!("new programs start at once ({ms} ms)"));
        }
        Self::tmux(s);
    }

    /// The runners run in a tmux server the LaunchAgent starts, not under the terminal, so the terminal's listing does not
    /// cover them (2026-11-04: a 1-line program took over 90 s there). Times a new program run by that server (tmux
    /// run-shell); PRW_FIRST_START_TMUX_MS stands in for it (the tests). No server running: not timed.
    fn tmux(s: &Setup) {
        let ms = match Self::from_env("PRW_FIRST_START_TMUX_MS") {
            Some(ms) => ms,
            None => {
                if Which::on_path("cc").is_none()
                    || !Setup::quiet(Command::new("tmux").arg("has-session"))
                {
                    return;
                }
                let Some(ms) = Self::with_new_program(|program| {
                    let mut cmd = Command::new("tmux");
                    cmd.arg("run-shell").arg(program);
                    Self::timed(cmd)
                }) else {
                    return;
                };
                ms
            }
        };
        if ms > 1000 {
            s.say(format!("the runners' tmux waits {} s for a new program: list /bin/bash and the tmux program under System Settings › Privacy & Security › Developer Tools (your choice)", ms / 1000));
        } else {
            s.say(format!(
                "new programs start at once in the runners' tmux ({ms} ms)"
            ));
        }
    }
}
